use nix::{
    sys::wait::{WaitStatus, waitpid},
    unistd::{ForkResult, fork},
};
use std::{
    ffi::CString,
    fs,
    io::{Read, Seek, Write},
    os::{fd::AsRawFd, unix::ffi::OsStrExt},
    path::{Path, PathBuf},
};

pub struct Session(pub tempfile::TempDir);
pub struct Output {
    pub code: i32,
    pub out: String,
    pub err: String,
}
impl Session {
    pub fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }
    pub fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }
    pub fn run(&self, bin: &str, args: &[&str], input: &str) -> Output {
        self.run_with_limit(bin, args, input, None)
    }
    pub fn run_with_limit(
        &self,
        bin: &str,
        args: &[&str],
        input: &str,
        limit: Option<libc::rlim_t>,
    ) -> Output {
        let path = Path::new(env!("CARGO_BIN_EXE_0-shell")).with_file_name(bin);
        let path = CString::new(path.as_os_str().as_bytes()).unwrap();
        let cwd = CString::new(self.0.path().as_os_str().as_bytes()).unwrap();
        let argv: Vec<_> = std::iter::once(bin)
            .chain(args.iter().copied())
            .map(|s| CString::new(s).unwrap())
            .collect();
        let env = [
            CString::new(format!("HOME={}", self.0.path().display())).unwrap(),
            CString::new("PATH=/bin:/usr/bin").unwrap(),
        ];
        let pointers = |v: &[CString]| {
            v.iter()
                .map(|s| s.as_ptr())
                .chain([std::ptr::null()])
                .collect::<Vec<_>>()
        };
        let argv_ptr = pointers(&argv);
        let env_ptr = pointers(&env);
        let mut stdin = tempfile::tempfile().unwrap();
        stdin.write_all(input.as_bytes()).unwrap();
        stdin.rewind().unwrap();
        let stdout = tempfile::tempfile().unwrap();
        let stderr = tempfile::tempfile().unwrap();
        // SAFETY: all buffers and fds are prepared above; the forked test child
        // uses only async-signal-safe calls before execve or _exit.
        let pid = unsafe {
            match fork().unwrap() {
                ForkResult::Parent { child } => child,
                ForkResult::Child => {
                    libc::alarm(10);
                    if let Some(n) = limit
                        && libc::setrlimit(
                            libc::RLIMIT_NOFILE,
                            &libc::rlimit {
                                rlim_cur: n,
                                rlim_max: n,
                            },
                        ) < 0
                    {
                        libc::_exit(124);
                    }
                    if libc::chdir(cwd.as_ptr()) < 0
                        || libc::dup2(stdin.as_raw_fd(), 0) < 0
                        || libc::dup2(stdout.as_raw_fd(), 1) < 0
                        || libc::dup2(stderr.as_raw_fd(), 2) < 0
                    {
                        libc::_exit(124);
                    }
                    libc::execve(path.as_ptr(), argv_ptr.as_ptr(), env_ptr.as_ptr());
                    libc::_exit(125);
                }
            }
        };
        let status = waitpid(pid, None).unwrap();
        let WaitStatus::Exited(_, code) = status else {
            panic!("{bin}: {status:?}")
        };
        assert!(!matches!(code, 124 | 125), "failed to launch {bin}");
        let read = |mut f: fs::File| {
            f.rewind().unwrap();
            let mut s = String::new();
            f.read_to_string(&mut s).unwrap();
            s
        };
        Output {
            code,
            out: read(stdout),
            err: read(stderr),
        }
    }
}
