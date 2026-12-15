use ast::Command;
use nix::{
    errno::Errno,
    fcntl::OFlag,
    libc,
    sys::{
        signal::{
            SaFlags, SigAction, SigHandler, SigSet,
            Signal::{self, *},
            kill, sigaction,
        },
        wait::{WaitStatus, waitpid},
    },
    unistd::{self, ForkResult, Pid},
};
use std::{
    ffi::CString,
    io::{self, IsTerminal},
    os::fd::{AsRawFd, OwnedFd},
};

fn disposition(sig: Signal, handler: SigHandler) -> io::Result<()> {
    let action = SigAction::new(handler, SaFlags::empty(), SigSet::empty());
    // SAFETY: only default/ignored dispositions, changed in a single-threaded process.
    unsafe { sigaction(sig, &action) }?;
    Ok(())
}

/// Keep the interpreter alive during interrupts and terminal handoff.
pub fn init_signals() -> io::Result<()> {
    disposition(SIGCHLD, SigHandler::SigDfl)?;
    for signal in [SIGINT, SIGQUIT, SIGTTOU, SIGTSTP] {
        disposition(signal, SigHandler::SigIgn)?;
    }
    Ok(())
}

type Pipe = (OwnedFd, OwnedFd);
fn pipe() -> io::Result<Pipe> {
    Ok(unistd::pipe2(OFlag::O_CLOEXEC)?)
}

struct Stage<'a> {
    cmd: &'a Command,
    env: &'a [CString],
    args: Vec<CString>,
    executable: io::Result<std::fs::File>,
    input: Option<OwnedFd>,
    next: Option<Pipe>,
}

impl Stage<'_> {
    fn child(self, gate: Option<Pipe>, group: Option<Pid>) -> io::Result<i32> {
        for sig in [SIGINT, SIGQUIT, SIGPIPE, SIGTTOU] {
            disposition(sig, SigHandler::SigDfl)?;
        }
        if let Some((read, write)) = gate {
            drop(write);
            unistd::setpgid(Pid::from_raw(0), group.unwrap_or(Pid::from_raw(0)))?;
            // EOF releases all stages together after the terminal handoff.
            unistd::read(&read, &mut [0])?;
        }
        if let Some(fd) = self.input {
            unistd::dup2_stdin(fd)?;
        }
        if let Some((read, write)) = self.next {
            drop(read);
            unistd::dup2_stdout(write)?;
        }
        let (input, output) = super::redirects(self.cmd)?;
        if let Some(file) = input {
            unistd::dup2_stdin(file)?;
        }
        if let Some(file) = output {
            unistd::dup2_stdout(file)?;
        }
        let error = match self.executable {
            Ok(file) => {
                // Use the already validated inode even if the directory entry
                // changes between resolution and execve. CLOEXEC closes it.
                let path = CString::new(format!("/proc/self/fd/{}", file.as_raw_fd()))?;
                match unistd::execve(&path, &self.args, self.env) {
                    Ok(never) => match never {},
                    Err(e) => io::Error::from(e),
                }
            }
            Err(e) => e,
        };
        eprintln!("Command '{}' not found", self.cmd.name);
        Ok(if error.kind() == io::ErrorKind::NotFound {
            127
        } else {
            126
        })
    }
}

fn reap(pid: Pid) -> io::Result<i32> {
    loop {
        match waitpid(pid, None) {
            Ok(WaitStatus::Exited(_, n)) => return Ok(n),
            Ok(WaitStatus::Signaled(_, s, _)) => return Ok(128 + s as i32),
            Ok(_) | Err(Errno::EINTR) => continue,
            Err(e) => return Err(e.into()),
        }
    }
}

pub(super) fn pipeline(cmds: &[Command]) -> io::Result<i32> {
    let env = resolver::environment()?;
    let tty = io::stdin();
    let foreground = if tty.is_terminal() {
        match unistd::tcgetpgrp(&tty) {
            Ok(p) if p == unistd::getpgrp() => Some(p),
            Ok(_) | Err(Errno::ENOTTY) => None,
            Err(e) => return Err(e.into()),
        }
    } else {
        None
    };
    let mut gate = foreground.map(|_| pipe()).transpose()?;
    let mut children = Vec::with_capacity(cmds.len());
    let launch = (|| -> io::Result<()> {
        let mut input = None;
        for (i, cmd) in cmds.iter().enumerate() {
            let stage = Stage {
                cmd,
                env: &env,
                args: resolver::arguments(cmd)?,
                executable: resolver::executable(&cmd.name),
                input,
                next: if i + 1 < cmds.len() {
                    Some(pipe()?)
                } else {
                    None
                },
            };
            // SAFETY: the shell is single-threaded. The child never returns to
            // the REPL or flushes inherited buffers; it execs or calls _exit.
            match unsafe { unistd::fork() }? {
                ForkResult::Child => {
                    let code = stage
                        .child(gate.take(), children.first().copied())
                        .unwrap_or_else(|e| {
                            eprintln!("0-shell: {e}");
                            1
                        });
                    // SAFETY: terminate only this forked copy, without running parent destructors.
                    unsafe { libc::_exit(code) }
                }
                ForkResult::Parent { child } => {
                    children.push(child);
                    if foreground.is_some() {
                        unistd::setpgid(child, children[0])?;
                    }
                    // Retain just the next read end; all other ends close here.
                    input = stage.next.map(|(read, _)| read);
                }
            }
        }
        if foreground.is_some()
            && let Some(group) = children.first()
        {
            unistd::tcsetpgrp(&tty, *group)?;
        }
        Ok(())
    })();
    if launch.is_err() {
        for &pid in &children {
            if let Err(e) = kill(pid, SIGKILL)
                && e != Errno::ESRCH
            {
                eprintln!("0-shell: kill: {e}");
            }
        }
    }
    drop(gate);
    let mut status = 0;
    let mut result = launch;
    for pid in children {
        match reap(pid) {
            Ok(n) => status = n,
            Err(e) => {
                result = Err(e);
            }
        }
    }
    if let Some(p) = foreground {
        unistd::tcsetpgrp(&tty, p)?;
    }
    result.map(|()| status)
}
