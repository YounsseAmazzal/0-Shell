use ast::Command;
use std::os::unix::ffi::OsStrExt;
use std::{env, ffi::CString, io};

pub fn executable(name: &str) -> io::Result<CString> {
    if !matches!(name, "echo" | "pwd" | "ls" | "cat") {
        return Err(io::ErrorKind::NotFound.into());
    }

    // Look only beside the shell, without following symlinks or searching PATH.
    let path = env::current_exe()?.with_file_name(name);
    if !path.symlink_metadata()?.is_file() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(CString::new(path.as_os_str().as_bytes())?)
}

pub fn arguments(cmd: &Command) -> io::Result<Vec<CString>> {
    let mut args = vec![CString::new(cmd.name.as_str())?];
    for arg in &cmd.args {
        args.push(CString::new(arg.as_str())?);
    }
    Ok(args)
}

pub fn environment() -> io::Result<Vec<CString>> {
    let mut vars = Vec::new();
    for (mut key, mut value) in env::vars_os() {
        if key == "PWD"
            && let Ok(dir) = env::current_dir()
        {
            value = dir.into_os_string();
        }
        key.push("=");
        key.push(value);
        vars.push(CString::new(key.as_bytes())?);
    }
    Ok(vars)
}
