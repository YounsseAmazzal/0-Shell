use std::{
    ffi::OsString,
    fs,
    io::{self, Write},
    os::unix::ffi::OsStrExt,
};

fn list_current_directory() -> io::Result<()> {
    let mut names: Vec<OsString> = fs::read_dir(".")?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<io::Result<_>>()?;
    names.sort();

    let mut stdout = io::stdout().lock();
    for name in names {
        if !name.as_bytes().starts_with(b".") {
            stdout.write_all(name.as_bytes())?;
            stdout.write_all(b"\n")?;
        }
    }
    stdout.flush()
}

fn main() -> std::process::ExitCode {
    utilities::utility!(b"ls");
    utilities::finish("ls", list_current_directory())
}
