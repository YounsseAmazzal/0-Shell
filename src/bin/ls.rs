use chrono::{DateTime, Local};
use std::ffi::{OsStr, OsString};
use std::fs::{self, Metadata};
use std::io::{self, Write};
use std::os::unix::{ffi::OsStrExt, fs::MetadataExt};
use std::path::Path;

// The file type goes before the permissions (-l) and after the name (-F).
fn file_type(mode: u32) -> (char, &'static str) {
    match mode & libc::S_IFMT {
        libc::S_IFDIR => ('d', "/"),
        libc::S_IFLNK => ('l', "@"),
        libc::S_IFIFO => ('p', "|"),
        libc::S_IFSOCK => ('s', "="),
        libc::S_IFCHR => ('c', ""),
        libc::S_IFBLK => ('b', ""),
        _ if mode & 0o111 != 0 => ('-', "*"),
        _ => ('-', ""),
    }
}

fn permissions(mode: u32) -> String {
    let mut text = String::new();
    // Owner, group, others. Each group has three bits: read, write, execute.
    for (shift, special, letter) in [(6, 0o4000, 's'), (3, 0o2000, 's'), (0, 0o1000, 't')] {
        let bits = mode >> shift;
        text.push(if bits & 4 != 0 { 'r' } else { '-' });
        text.push(if bits & 2 != 0 { 'w' } else { '-' });
        let execute = bits & 1 != 0;
        text.push(match (execute, mode & special != 0) {
            (true, true) => letter,
            (false, true) => letter.to_ascii_uppercase(),
            (true, false) => 'x',
            (false, false) => '-',
        });
    }
    text
}

fn entry(path: &Path, name: &OsStr, info: &Metadata, flags: &str) -> io::Result<OsString> {
    let (kind, suffix) = file_type(info.mode());
    let mut line = OsString::new();
    if flags.contains('l') {
        let time = DateTime::<Local>::from(info.modified()?);
        line.push(format!(
            "{kind}{} {} {} {} {:>8} {} ",
            permissions(info.mode()),
            info.nlink(),
            info.uid(),
            info.gid(),
            info.len(),
            time.format("%Y-%m-%d %H:%M")
        ));
    }
    line.push(name);
    if flags.contains('F') {
        line.push(suffix);
    }
    if flags.contains('l') && info.is_symlink() {
        line.push(" -> ");
        line.push(fs::read_link(path)?);
    }
    Ok(line)
}

fn directory_names(path: &Path, all: bool) -> io::Result<Vec<OsString>> {
    let mut names = Vec::new();
    if all {
        names.extend([OsString::from("."), OsString::from("..")]);
    }
    for entry in fs::read_dir(path)? {
        let name = entry?.file_name();
        if all || !name.as_bytes().starts_with(b".") {
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
}

fn list(path: &Path, flags: &str, multiple: bool) -> io::Result<()> {
    let mut out = io::stdout().lock();
    let info = path.symlink_metadata()?;
    let long = flags.contains('l');
    let details = long || flags.contains('F');
    let follow_link = info.is_symlink() && !details && path.is_dir();
    if !info.is_dir() && !follow_link {
        let line = entry(path, path.as_os_str(), &info, flags)?;
        out.write_all(line.as_bytes())?;
        return writeln!(out);
    }

    let mut lines = directory_names(path, flags.contains('a'))?;
    if multiple {
        out.write_all(path.as_os_str().as_bytes())?;
        writeln!(out, ":")?;
    }
    if details {
        let mut blocks = 0;
        for name in &mut lines {
            let file = path.join(name.as_os_str());
            let info = file.symlink_metadata()?;
            blocks += info.blocks();
            *name = entry(&file, name, &info, flags)?;
        }
        if long {
            // Linux counts 512-byte blocks, ls reports KiB.
            writeln!(out, "total {}", blocks.div_ceil(2))?;
        }
    }
    for line in lines {
        out.write_all(line.as_bytes())?;
        writeln!(out)?;
    }
    out.flush()
}

fn main() -> std::process::ExitCode {
    let args = utilities::operands();
    let (flags, paths) = match utilities::flags(&args, "aFl") {
        Ok(parsed) => parsed,
        Err(error) => return utilities::finish("ls", Err(error)),
    };
    if paths.is_empty() {
        return utilities::finish("ls", list(Path::new("."), &flags, false));
    }
    utilities::each("ls", paths, |path| list(path, &flags, paths.len() > 1))
}
