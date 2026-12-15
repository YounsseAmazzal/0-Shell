use std::{
    io::{self, Write},
    os::unix::ffi::OsStrExt,
};
fn pwd() -> io::Result<()> {
    if !utilities::operands().is_empty() {
        return Err(io::Error::other("unexpected operand"));
    }
    let mut out = io::stdout().lock();
    out.write_all(std::env::current_dir()?.as_os_str().as_bytes())?;
    out.write_all(b"\n")?;
    out.flush()
}
fn main() -> std::process::ExitCode {
    utilities::utility!(b"pwd");
    utilities::finish("pwd", pwd())
}
