mod process;
use ast::{Command, Redirect};
pub use process::init_signals;
use std::fs::{File, OpenOptions};
use std::{env, io};

pub fn run(pipeline: &[Command], status: i32) -> io::Result<i32> {
    // Only cd and exit run in the shell itself.
    let Some(cmd) = pipeline
        .iter()
        .find(|cmd| cmd.name == "cd" || cmd.name == "exit")
    else {
        return process::pipeline(pipeline);
    };
    if pipeline.len() > 1 {
        return Err(io::Error::other("built-ins cannot be piped"));
    }

    // A failed redirect must stop cd or exit before it changes the shell.
    redirects(cmd)?;
    if cmd.name == "exit" {
        let code = match cmd.args.as_slice() {
            [] => status,
            [arg] => match arg.parse::<i64>() {
                Ok(number) => number.rem_euclid(256) as i32,
                Err(_) => {
                    eprintln!("exit: numeric argument required");
                    2
                }
            },
            _ => return Err(io::Error::other("exit: too many arguments")),
        };
        std::process::exit(code);
    }

    let path = match cmd.args.as_slice() {
        [] => env::var_os("HOME").ok_or_else(|| io::Error::other("cd: HOME not set"))?,
        [path] => path.into(),
        _ => return Err(io::Error::other("cd: too many arguments")),
    };
    env::set_current_dir(&path)
        .map_err(|e| io::Error::other(format!("cd: {}: {e}", path.to_string_lossy())))?;
    Ok(0)
}

// Open files in order. Replacing a File closes the previous one.
fn redirects(cmd: &Command) -> io::Result<(Option<File>, Option<File>)> {
    let mut input = None;
    let mut output = None;
    for (kind, path) in &cmd.redirects {
        let file = match kind {
            Redirect::Input => File::open(path),
            Redirect::Output => File::create(path),
            Redirect::Append => OpenOptions::new().create(true).append(true).open(path),
        }
        .map_err(|e| io::Error::other(format!("{path}: {e}")))?;
        match kind {
            Redirect::Input => input = Some(file),
            _ => output = Some(file),
        }
    }
    Ok((input, output))
}
