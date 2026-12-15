//! Late expansion and local executable lookup. No PATH search.
use ast::{Command, Redirect};
use object::{Object, ObjectSection, read::ReadCache};
use std::{
    env,
    ffi::CString,
    fs::{File, OpenOptions},
    io,
    os::unix::{
        ffi::OsStrExt,
        fs::{OpenOptionsExt, PermissionsExt},
    },
    path::{Path, PathBuf},
};

/// Open and pin a supported workspace utility beside the running shell.
pub fn executable(name: &str) -> io::Result<File> {
    let mut dir = env::current_exe()?;
    dir.pop();
    let path = lookup(&dir, name)?;
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    // Read only the ELF headers and marker. This catches misplaced binaries
    // and scripts; the installation directory itself must still be trusted.
    let cache = ReadCache::new(&file);
    let binary = object::File::parse(&cache).map_err(|_| io::ErrorKind::InvalidData)?;
    let marker = binary
        .section_by_name(".zero_shell")
        .and_then(|section| section.data().ok());
    if marker != Some(name.as_bytes()) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(file)
}
fn lookup(dir: &Path, name: &str) -> io::Result<PathBuf> {
    if !matches!(
        name,
        "echo" | "cat" | "ls" | "pwd" | "rm" | "cp" | "mv" | "mkdir"
    ) {
        return Err(io::ErrorKind::NotFound.into());
    }
    let path = dir.join(name);
    let m = path.symlink_metadata()?;
    if !m.is_file() || m.permissions().mode() & 0o111 == 0 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(path)
}

/// Collect NUL-terminated environment entries without losing non-UTF-8 values.
pub fn environment() -> io::Result<Vec<CString>> {
    env::vars_os()
        .map(|(mut k, v)| {
            let pwd = k == "PWD";
            k.push("=");
            if pwd && let Ok(dir) = env::current_dir() {
                k.push(dir);
            } else {
                k.push(v);
            }
            Ok(CString::new(k.as_bytes())?)
        })
        .collect()
}

/// Prepare execve's argument vector including argv[0].
pub fn arguments(cmd: &Command) -> io::Result<Vec<CString>> {
    std::iter::once(&cmd.name)
        .chain(&cmd.args)
        .map(|s| Ok(CString::new(s.as_bytes())?))
        .collect()
}

/// Expand only the next pipeline so `$?` and `$PWD` see previous effects.
pub fn expand(cmd: &mut Command, status: i32) {
    for s in
        std::iter::once(&mut cmd.name)
            .chain(&mut cmd.args)
            .chain(cmd.redirects.iter_mut().map(|r| match r {
                Redirect::Input(s) | Redirect::Output(s) | Redirect::Append(s) => s,
            }))
    {
        *s = word(s, status);
    }
}
fn variable(key: &str) -> String {
    if key == "PWD"
        && let Ok(dir) = env::current_dir()
    {
        return dir.to_string_lossy().into_owned();
    }
    env::var(key).unwrap_or_default()
}
fn word(s: &str, status: i32) -> String {
    let mut result = String::new();
    let mut chars = s.chars().peekable();
    if s == "~" || s.starts_with("~/") {
        chars.next();
        result.push_str(&variable("HOME"));
    }
    while let Some(c) = chars.next() {
        if c != '$' {
            result.push(c);
            continue;
        }
        if chars.next_if_eq(&'?').is_some() {
            result.push_str(&status.to_string());
            continue;
        }
        let mut key = String::new();
        if chars.next_if_eq(&'{').is_some() {
            while let Some(c) = chars.next_if(|c| *c != '}') {
                key.push(c);
            }
            if chars.next().is_none() {
                result.push_str("${");
                result.push_str(&key);
                break;
            }
        } else {
            while let Some(c) = chars.next_if(|c| c.is_ascii_alphanumeric() || *c == '_') {
                key.push(c);
            }
            if key.is_empty() {
                result.push('$');
                continue;
            }
        }
        result.push_str(&variable(&key));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tilde_expansion() {
        assert_eq!(
            word("~/documents", 0),
            format!("{}/documents", variable("HOME"))
        );
    }
    #[test]
    fn tilde_alone() {
        assert_eq!(word("~", 0), variable("HOME"));
    }
    #[test]
    fn env_var_expansion() {
        assert_eq!(word("$HOME", 0), variable("HOME"));
    }
    #[test]
    fn braced_env_var() {
        assert_eq!(word("${HOME}", 0), variable("HOME"));
    }
    #[test]
    fn no_dollar() {
        assert_eq!(word("plaintext", 0), "plaintext");
    }
    #[test]
    fn empty_word() {
        assert_eq!(word("", 0), "");
    }
    #[test]
    fn resolve_command() {
        let mut c = Command::new("echo");
        c.args = vec!["$HOME".into(), "$?".into()];
        expand(&mut c, 42);
        assert_eq!(c.args, [variable("HOME"), "42".into()]);
    }
    #[test]
    fn local_only() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("ls");
        assert!(lookup(dir.path(), "ls").is_err());
        std::fs::copy(env::current_exe().unwrap(), &file).unwrap();
        assert_eq!(lookup(dir.path(), "ls").unwrap(), file);
        std::os::unix::fs::symlink(file, dir.path().join("cat")).unwrap();
        assert!(lookup(dir.path(), "cat").is_err());
    }
}
