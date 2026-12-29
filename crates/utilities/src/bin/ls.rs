use std::{
    ffi::{OsStr, OsString},
    fs,
    io::{self, Write},
    os::unix::{
        ffi::OsStrExt,
        fs::{FileTypeExt, MetadataExt},
    },
    path::Path,
};

fn print_name(path: &Path, name: &OsStr, classify: bool, out: &mut impl Write) -> io::Result<()> {
    out.write_all(name.as_bytes())?;
    if classify {
        let metadata = fs::symlink_metadata(path)?;
        let kind = metadata.file_type();
        let mark = if kind.is_dir() {
            "/"
        } else if kind.is_symlink() {
            "@"
        } else if kind.is_fifo() {
            "|"
        } else if kind.is_socket() {
            "="
        } else if metadata.mode() & 0o111 != 0 {
            "*"
        } else {
            ""
        };
        out.write_all(mark.as_bytes())?;
    }
    out.write_all(b"\n")
}

fn list_path(path: &Path, multiple: bool, flags: &str, stdout: &mut impl Write) -> io::Result<()> {
    let metadata = fs::metadata(path).or_else(|_| fs::symlink_metadata(path))?;
    if !metadata.is_dir() {
        return print_name(path, path.as_os_str(), flags.contains('F'), stdout);
    }

    let mut names: Vec<OsString> = fs::read_dir(path)?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<io::Result<_>>()?;
    if flags.contains('a') {
        names.extend([OsString::from("."), OsString::from("..")]);
    }
    names.sort();

    if multiple {
        writeln!(stdout, "{}:", path.display())?;
    }
    for name in names {
        if flags.contains('a') || !name.as_bytes().starts_with(b".") {
            print_name(&path.join(&name), &name, flags.contains('F'), stdout)?;
        }
    }
    Ok(())
}

fn main() -> std::process::ExitCode {
    utilities::utility!(b"ls");
    let args = utilities::operands();
    let (flags, operands) = match utilities::flags(&args, "aF") {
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
        list_path(path, paths.len() > 1, &flags, &mut stdout)?;
        stdout.flush()
    })
}
