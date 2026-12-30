use std::{env, ffi::OsString, io, path::Path, process::ExitCode};

pub fn operands() -> Vec<OsString> {
    env::args_os().skip(1).collect()
}

pub fn finish(name: &str, result: io::Result<()>) -> ExitCode {
    if let Err(error) = result {
        eprintln!("{name}: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

pub fn each(
    name: &str,
    paths: &[OsString],
    mut run: impl FnMut(&Path) -> io::Result<()>,
) -> ExitCode {
    let mut status = ExitCode::SUCCESS;
    for path in paths {
        let path = Path::new(path);
        if let Err(error) = run(path) {
            eprintln!("{name}: {}: {error}", path.display());
            status = ExitCode::FAILURE;
        }
    }
    status
}

// Read options until the first path or "--".
pub fn flags<'a>(mut args: &'a [OsString], allowed: &str) -> io::Result<(String, &'a [OsString])> {
    let mut flags = String::new();
    while let Some(arg) = args.first() {
        let arg = arg.to_string_lossy();
        if !arg.starts_with('-') || arg == "-" {
            break;
        }
        args = &args[1..];
        if arg == "--" {
            break;
        }
        for flag in arg.chars().skip(1) {
            if !allowed.contains(flag) {
                return Err(io::Error::other(format!("invalid option: -{flag}")));
            }
            flags.push(flag);
        }
    }
    Ok((flags, args))
}
