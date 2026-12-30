use super::redirects;
use ast::Command;
use nix::errno::Errno;
use nix::sys::signal::Signal::*;
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, kill, sigaction};
use nix::sys::wait::{WaitStatus, waitpid};
use nix::unistd::{ForkResult, Pid, dup2_stdin, dup2_stdout, execve, fork, pipe};
use std::{io, os::fd::OwnedFd};

// Interrupt the prompt's read without exiting the shell.
extern "C" fn interrupt(_: i32) {}

fn signal(sig: Signal, handler: SigHandler) -> io::Result<()> {
    let action = SigAction::new(handler, SaFlags::empty(), SigSet::empty());
    // SAFETY: the only custom handler is empty.
    unsafe { sigaction(sig, &action) }?;
    Ok(())
}

pub fn init_signals() -> io::Result<()> {
    signal(SIGCHLD, SigHandler::SigDfl)?;
    signal(SIGINT, SigHandler::Handler(interrupt))
}

fn exec(cmd: &Command) -> io::Result<()> {
    let path = resolver::executable(&cmd.name)?;
    let args = resolver::arguments(cmd)?;
    let vars = resolver::environment()?;
    execve(&path, &args, &vars)?
}

fn child(cmd: &Command, input: Option<OwnedFd>, output: Option<OwnedFd>) -> io::Result<i32> {
    signal(SIGINT, SigHandler::SigDfl)?;
    signal(SIGPIPE, SigHandler::SigDfl)?;
    // Explicit file redirects take priority over pipes.
    let (from, to) = redirects(cmd)?;
    if let Some(fd) = from.map(OwnedFd::from).or(input) {
        dup2_stdin(fd)?;
    }
    if let Some(fd) = to.map(OwnedFd::from).or(output) {
        dup2_stdout(fd)?;
    }
    if let Err(e) = exec(cmd) {
        eprintln!("Command '{}' not found", cmd.name);
        let missing = e.kind() == io::ErrorKind::NotFound;
        return Ok(if missing { 127 } else { 126 });
    }
    Ok(0)
}

fn launch(cmds: &[Command], children: &mut Vec<Pid>) -> io::Result<()> {
    let mut input = None;
    for (i, cmd) in cmds.iter().enumerate() {
        let mut next = None;
        if i + 1 < cmds.len() {
            next = Some(pipe()?);
        }
        // SAFETY: single-threaded shell. The child calls execve or _exit.
        match unsafe { fork() }? {
            ForkResult::Child => {
                let output = next.map(|(_, write)| write);
                let code = child(cmd, input, output).unwrap_or_else(|e| {
                    eprintln!("0-shell: {e}");
                    1
                });
                // SAFETY: exit only the child without flushing inherited buffers.
                unsafe { libc::_exit(code) }
            }
            ForkResult::Parent { child } => {
                children.push(child);
                input = next.map(|(read, _)| read);
            }
        }
    }
    Ok(())
}

pub fn pipeline(cmds: &[Command]) -> io::Result<i32> {
    let mut children = Vec::new();
    let mut result = launch(cmds, &mut children);
    if result.is_err() {
        for &pid in &children {
            let _ = kill(pid, SIGKILL);
        }
    }

    // Wait in launch order so the final command determines the status.
    let mut status = 0;
    for pid in children {
        loop {
            match waitpid(pid, None) {
                Ok(WaitStatus::Exited(_, code)) => status = code,
                Ok(WaitStatus::Signaled(_, sig, _)) => status = 128 + sig as i32,
                Ok(_) | Err(Errno::EINTR) => continue,
                Err(e) => result = Err(e.into()),
            }
            break;
        }
    }
    result.map(|_| status)
}
