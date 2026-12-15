use std::{
    fs::File,
    io::{self, Write},
    os::{fd::AsFd, unix::fs::MetadataExt},
    path::Path,
};
fn main() -> std::process::ExitCode {
    utilities::utility!(b"cat");
    let mut paths = utilities::operands();
    if paths.is_empty() {
        paths.push("-".into());
    }
    let mut out = io::stdout().lock();
    utilities::each("cat", &paths, |p| {
        let mut input = if p == Path::new("-") {
            File::from(io::stdin().as_fd().try_clone_to_owned()?)
        } else {
            File::open(p)?
        };
        let src = input.metadata()?;
        if src.is_file() {
            let dst = File::from(out.as_fd().try_clone_to_owned()?).metadata()?;
            if (src.dev(), src.ino()) == (dst.dev(), dst.ino()) {
                return Err(io::Error::other("input file is output file"));
            }
        }
        io::copy(&mut input, &mut out)?;
        out.flush()
    })
}
