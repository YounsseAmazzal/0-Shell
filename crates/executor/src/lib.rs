//! Single-threaded foreground execution. Only the parent changes shell state.
mod process;
use ast::{Command, Redirect, Sequence};
pub use process::init_signals;
use std::{
    env,
    fs::{File, OpenOptions},
    io::{self, Write},
};

/// Persistent state shared by consecutive input lines.
#[derive(Default)]
pub struct Shell {
    pub status: i32,
    pub exiting: bool,
}

impl Shell {
    /// Run an already validated sequence on the single-threaded shell thread.
    pub fn execute(&mut self, seq: Sequence) {
        for mut pipeline in seq.0 {
            if self.exiting {
                break;
            }
            for cmd in &mut pipeline.0 {
                resolver::expand(cmd, self.status);
            }
            self.status = match self.run(&pipeline.0) {
                Ok(code) => code,
                Err(e) => {
                    eprintln!("0-shell: {e}");
                    1
                }
            };
        }
    }
    fn run(&mut self, cmds: &[Command]) -> io::Result<i32> {
        if !cmds
            .iter()
            .any(|c| matches!(c.name.as_str(), "cd" | "exit" | "clear"))
        {
            return process::pipeline(cmds);
        }
        let [cmd] = cmds else {
            return Err(io::Error::other("built-ins cannot be piped"));
        };
        // Built-ins never read stdin. Validate opens and route clear directly, so
        // failures cannot leave the shell's own terminal descriptors redirected.
        let (_, output) = redirects(cmd)?;
        match cmd.name.as_str() {
            "cd" => {
                let target = match cmd.args.as_slice() {
                    [] => {
                        env::var_os("HOME").ok_or_else(|| io::Error::other("cd: HOME not set"))?
                    }
                    [path] => path.into(),
                    _ => return Err(io::Error::other("cd: too many arguments")),
                };
                env::set_current_dir(&target).map_err(|e| {
                    io::Error::other(format!("cd: {}: {e}", target.to_string_lossy()))
                })?;
            }
            "exit" => {
                let code = match cmd.args.as_slice() {
                    [] => self.status,
                    [arg] => match arg.parse::<i64>() {
                        Ok(n) => n.rem_euclid(256) as i32,
                        Err(_) => {
                            eprintln!("exit: numeric argument required");
                            2
                        }
                    },
                    _ => return Err(io::Error::other("exit: too many arguments")),
                };
                self.exiting = true;
                return Ok(code);
            }
            _ => {
                let bytes = b"\x1b[2J\x1b[H";
                if let Some(mut file) = output {
                    file.write_all(bytes)?;
                } else {
                    let mut out = io::stdout().lock();
                    out.write_all(bytes)?;
                    out.flush()?;
                }
            }
        }
        Ok(0)
    }
}

// File/OpenOptions use open(2) with CLOEXEC and mode 0666 subject to umask.
// Replacing an earlier redirect closes it immediately via File::drop.
fn redirects(cmd: &Command) -> io::Result<(Option<File>, Option<File>)> {
    let (mut input, mut output) = (None, None);
    for r in &cmd.redirects {
        let (slot, path, file) = match r {
            Redirect::Input(p) => (&mut input, p, File::open(p)),
            Redirect::Output(p) => (&mut output, p, File::create(p)),
            Redirect::Append(p) => (
                &mut output,
                p,
                OpenOptions::new().create(true).append(true).open(p),
            ),
        };
        *slot = Some(file.map_err(|e| io::Error::other(format!("{path}: {e}")))?);
    }
    Ok((input, output))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exit_status() {
        let mut sh = Shell {
            status: 23,
            exiting: false,
        };
        assert_eq!(sh.run(&[Command::new("exit")]).unwrap(), 23);
        assert!(sh.exiting);
    }
    #[test]
    fn invalid_cd() {
        let mut c = Command::new("cd");
        c.args = vec!["a".into(), "b".into()];
        assert!(
            Shell::default()
                .run(&[c])
                .unwrap_err()
                .to_string()
                .contains("too many")
        );
    }
}
