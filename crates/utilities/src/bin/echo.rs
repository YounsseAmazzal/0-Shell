use std::{
    io::{self, Write},
    os::unix::ffi::OsStrExt,
};
fn echo() -> io::Result<()> {
    let args = utilities::operands();
    let start = args
        .iter()
        .take_while(|s| {
            s.as_bytes()
                .strip_prefix(b"-")
                .is_some_and(|rest| !rest.is_empty() && rest.iter().all(|&b| b == b'n'))
        })
        .count();
    let mut out = io::stdout().lock();
    for (i, a) in args[start..].iter().enumerate() {
        if i > 0 {
            out.write_all(b" ")?;
        }
        out.write_all(a.as_bytes())?;
    }
    if start == 0 {
        out.write_all(b"\n")?;
    }
    out.flush()
}
fn main() -> std::process::ExitCode {
    utilities::utility!(b"echo");
    utilities::finish("echo", echo())
}
