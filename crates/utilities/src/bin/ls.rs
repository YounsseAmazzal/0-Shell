use std::{
    ffi::{OsStr, OsString},
    fs::{self, Metadata},
    io::{self, Write},
    os::unix::{
        ffi::OsStrExt,
        fs::{FileTypeExt, MetadataExt},
    },
    path::Path,
};

// The first character is for -l, the suffix is for -F.
fn file_type(info: &Metadata) -> (char, &'static str) {
    let kind = info.file_type();
    if kind.is_dir() {
        ('d', "/")
    } else if kind.is_symlink() {
        ('l', "@")
    } else if kind.is_fifo() {
        ('p', "|")
    } else if kind.is_socket() {
        ('s', "=")
    } else if kind.is_char_device() {
        ('c', "")
    } else if kind.is_block_device() {
        ('b', "")
    } else if info.mode() & 0o111 != 0 {
        ('-', "*")
    } else {
        ('-', "")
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

fn local_time(seconds: libc::time_t) -> io::Result<String> {
    let mut buffer = std::mem::MaybeUninit::uninit();
    // SAFETY: localtime_r initializes the supplied tm on success.
    let time = unsafe {
        if libc::localtime_r(&seconds, buffer.as_mut_ptr()).is_null() {
            return Err(io::Error::last_os_error());
        }
        buffer.assume_init()
    };
    Ok(format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        time.tm_year + 1900,
        time.tm_mon + 1,
        time.tm_mday,
        time.tm_hour,
        time.tm_min
    ))
}

fn print_entry(
    path: &Path,
    name: &OsStr,
    info: &Metadata,
    flags: &str,
    out: &mut impl Write,
) -> io::Result<()> {
    let (kind, suffix) = file_type(info);
    if flags.contains('l') {
        write!(
            out,
            "{kind}{} {} {} {} {:>8} {} ",
            permissions(info.mode()),
            info.nlink(),
            info.uid(),
            info.gid(),
            info.len(),
            local_time(info.mtime())?
        )?;
    }
    out.write_all(name.as_bytes())?;
    if flags.contains('F') {
        out.write_all(suffix.as_bytes())?;
    }
    if flags.contains('l') && info.is_symlink() {
        out.write_all(b" -> ")?;
        out.write_all(fs::read_link(path)?.as_os_str().as_bytes())?;
    }
    out.write_all(b"\n")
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

fn list_path(path: &Path, multiple: bool, flags: &str, stdout: &mut impl Write) -> io::Result<()> {
    let long = flags.contains('l');
    let info = path.symlink_metadata()?;
    let follow_dir = !long && info.is_symlink() && path.is_dir();
    if !info.is_dir() && !follow_dir {
        return print_entry(path, path.as_os_str(), &info, flags, stdout);
    }

    let names = directory_names(path, flags.contains('a'))?;
    if multiple {
        stdout.write_all(path.as_os_str().as_bytes())?;
        writeln!(stdout, ":")?;
    }
    if !long && !flags.contains('F') {
        for name in names {
            stdout.write_all(name.as_bytes())?;
            writeln!(stdout)?;
        }
        return Ok(());
    }

    let mut entries = Vec::new();
    let mut blocks = 0u64;
    for name in names {
        let info = path.join(&name).symlink_metadata()?;
        blocks += info.blocks();
        entries.push((name, info));
    }
    if long {
        // Linux counts 512-byte blocks, ls reports KiB.
        writeln!(stdout, "total {}", blocks.div_ceil(2))?;
    }
    for (name, info) in entries {
        print_entry(&path.join(&name), &name, &info, flags, stdout)?;
    }
    Ok(())
}

fn main() -> std::process::ExitCode {
    utilities::utility!(b"ls");
    let args = utilities::operands();
    let (flags, operands) = match utilities::flags(&args, "aFl") {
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
