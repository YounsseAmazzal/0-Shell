use std::{
    ffi::OsString,
    fs,
    io::{self, Write},
    os::unix::ffi::OsStrExt,
    path::Path,
};

fn list_path(
    path: &Path,
    multiple: bool,
    show_all: bool,
    stdout: &mut impl Write,
) -> io::Result<()> {
    let metadata = fs::metadata(path).or_else(|_| fs::symlink_metadata(path))?;
    if !metadata.is_dir() {
        stdout.write_all(path.as_os_str().as_bytes())?;
        return stdout.write_all(b"\n");
    }

    let mut names: Vec<OsString> = fs::read_dir(path)?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<io::Result<_>>()?;
    if show_all {
        names.extend([OsString::from("."), OsString::from("..")]);
    }
    names.sort();

    if multiple {
        writeln!(stdout, "{}:", path.display())?;
    }
    for name in names {
        if show_all || !name.as_bytes().starts_with(b".") {
            stdout.write_all(name.as_bytes())?;
            stdout.write_all(b"\n")?;
        }
    }
    Ok(())
}

fn main() -> std::process::ExitCode {
    utilities::utility!(b"ls");
    let args = utilities::operands();
    let (flags, operands) = match utilities::flags(&args, "a") {
        Ok(parsed) => parsed,
        Err(error) => return utilities::finish("ls", Err(error)),
    };
    let current = [OsString::from(".")];
    let paths: &[OsString] = if operands.is_empty() {
        &current
    } else {
        operands
    };
    let mut stdout = io::stdout().lock();
    utilities::each("ls", paths, |path| {
        list_path(path, paths.len() > 1, flags.contains('a'), &mut stdout)?;
        stdout.flush()
    })
}
