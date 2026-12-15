//! Shared argument handling and file operations for the standalone utilities.
use std::{
    env,
    ffi::OsString,
    fs, io,
    os::unix::fs::{MetadataExt, symlink},
    path::{Path, PathBuf},
    process::ExitCode,
};

/// Mark a standalone utility with its Cargo target name. The resolver checks
/// this ELF section before launch to distinguish utilities from namesakes.
#[macro_export]
macro_rules! utility {
    ($name:literal) => {
        // SAFETY: a private, read-only data section with no loader semantics.
        #[unsafe(link_section = ".zero_shell")]
        static ID: [u8; $name.len()] = *$name;
        std::hint::black_box(&ID);
    };
}

/// Collect operands without converting Unix filenames to UTF-8.
pub fn operands() -> Vec<OsString> {
    env::args_os().skip(1).collect()
}

/// Report a failed utility on stderr and propagate failure to waitpid.
pub fn finish(name: &str, r: io::Result<()>) -> ExitCode {
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{name}: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Continue processing independent operands even if one fails.
pub fn each(
    name: &str,
    args: &[OsString],
    mut operation: impl FnMut(&Path) -> io::Result<()>,
) -> ExitCode {
    if args.is_empty() {
        return finish(name, Err(io::Error::other("missing operand")));
    }
    let mut code = ExitCode::SUCCESS;
    for arg in args {
        let path = Path::new(arg);
        if let Err(e) = operation(path) {
            eprintln!("{name}: {}: {e}", path.display());
            code = ExitCode::FAILURE;
        }
    }
    code
}

/// Parse leading combined flags, respecting `--`.
pub fn flags<'a>(args: &'a [OsString], allowed: &str) -> io::Result<(String, &'a [OsString])> {
    let mut flags = String::new();
    let mut rest = args;
    while let Some(first) = rest.first() {
        let s = first.to_string_lossy();
        if s == "--" {
            rest = &rest[1..];
            break;
        }
        if !s.starts_with('-') || s == "-" {
            break;
        }
        for ch in s[1..].chars() {
            if !allowed.contains(ch) {
                return Err(io::Error::other(format!("invalid option: -{ch}")));
            }
            flags.push(ch);
        }
        rest = &rest[1..];
    }
    Ok((flags, rest))
}

/// Remove a directory tree only when explicitly requested. Never follow a symlink.
pub fn remove(path: &Path, recursive: bool) -> io::Result<()> {
    if recursive && path.symlink_metadata()?.is_dir() {
        let canonical = path.canonicalize()?;
        if canonical.parent().is_none()
            || path.file_name().is_none()
            || path
                .as_os_str()
                .as_encoded_bytes()
                .rsplit(|b| *b == b'/')
                .find(|part| !part.is_empty())
                == Some(b".")
        {
            return Err(io::Error::other("refusing to remove root, . or .."));
        }
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

fn copy(src: &Path, dst: &Path, recursive: bool) -> io::Result<()> {
    let m = src.symlink_metadata()?;
    if let Ok(other) = dst.symlink_metadata() {
        if (m.dev(), m.ino()) == (other.dev(), other.ino()) {
            return Err(io::Error::other("same file"));
        }
        if other.is_symlink() {
            return Err(io::Error::other("refusing to overwrite a symbolic link"));
        }
    }
    if m.is_symlink() {
        return symlink(fs::read_link(src)?, dst);
    }
    if m.is_dir() {
        if !recursive {
            return Err(io::Error::other("directory requires -r"));
        }
        let resolved = if dst.exists() {
            dst.canonicalize()?
        } else {
            let parent = dst.parent().unwrap_or(Path::new("."));
            let parent = if parent.as_os_str().is_empty() {
                Path::new(".")
            } else {
                parent
            };
            parent.canonicalize()?.join(
                dst.file_name()
                    .ok_or_else(|| io::Error::other("invalid destination"))?,
            )
        };
        if resolved.starts_with(src.canonicalize()?) {
            return Err(io::Error::other("cannot copy a directory into itself"));
        }
        if !dst.is_dir() {
            fs::create_dir(dst)?;
        }
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            copy(&entry.path(), &dst.join(entry.file_name()), true)?;
        }
    } else if m.is_file() {
        fs::copy(src, dst)?;
    } else {
        return Err(io::Error::other("unsupported file type"));
    }
    Ok(())
}

fn move_path(src: &Path, dst: &Path) -> io::Result<()> {
    match fs::rename(src, dst) {
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {
            if dst.symlink_metadata().is_ok() {
                return Err(io::Error::other("cross-device destination already exists"));
            }
            copy(src, dst, true)?;
            remove(src, true)
        }
        result => result,
    }
}

/// Apply cp/mv destination-directory semantics to one or more sources.
pub fn transfer(moving: bool) -> ExitCode {
    let name = if moving { "mv" } else { "cp" };
    let args = operands();
    let (opts, paths) = match flags(&args, if moving { "" } else { "rR" }) {
        Ok(v) => v,
        Err(e) => return finish(name, Err(e)),
    };
    let [sources @ .., last] = paths else {
        return finish(name, Err(io::Error::other("missing operands")));
    };
    let dest = Path::new(last);
    let directory = dest.is_dir();
    if sources.len() > 1 && !directory {
        return finish(name, Err(io::Error::other("target must be a directory")));
    }
    each(name, sources, |src| {
        let target = if directory {
            dest.join(
                src.file_name()
                    .ok_or_else(|| io::Error::other("invalid source name"))?,
            )
        } else {
            PathBuf::from(dest)
        };
        let result = if moving {
            move_path(src, &target)
        } else {
            copy(src, &target, !opts.is_empty())
        };
        result.map_err(|e| io::Error::other(format!("{}: {e}", target.display())))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn combined_flags_and_terminator() {
        let args = ["-la".into(), "-F".into(), "--".into(), "-dir".into()];
        let (f, p) = flags(&args, "laF").unwrap();
        assert_eq!(f, "laF");
        assert_eq!(p, &args[3..]);
    }
    #[test]
    fn unknown_flag() {
        assert!(flags(&["-z".into()], "r").is_err());
    }
}
