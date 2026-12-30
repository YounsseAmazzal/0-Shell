mod common;
const BINARY: &str = env!("CARGO_BIN_EXE_echo");
use common::Session;
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
};
impl Session {
    fn ok(&self, bin: &str, args: &[&str]) -> String {
        let r = self.run(bin, args, "");
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(r.err.is_empty());
        r.out
    }
    fn fail(&self, bin: &str, args: &[&str]) {
        let r = self.run(bin, args, "");
        assert_eq!(r.code, 1);
        assert!(!r.err.is_empty());
    }
}
#[test]
fn echo() {
    let s = Session::new();
    assert_eq!(s.ok("echo", &[]), "\n");
    assert_eq!(s.ok("echo", &["-nn", "-n", "a", "", "b"]), "a  b");
    assert_eq!(s.ok("echo", &["-nk", "hello", "-n"]), "-nk hello -n\n");
}
#[test]
fn pwd() {
    let s = Session::new();
    assert_eq!(s.ok("pwd", &[]).trim(), s.0.path().to_str().unwrap());
    s.fail("pwd", &["extra"]);
}
#[test]
#[ignore = "waiting for crates/utilities/src/bin/mkdir.rs"]
fn mkdir() {
    let s = Session::new();
    s.ok("mkdir", &["a", "b"]);
    assert!(s.path("a").is_dir() && s.path("b").is_dir());
    s.fail("mkdir", &["a"]);
    s.fail("mkdir", &["missing/sub"]);
    s.fail("mkdir", &[]);
}
#[test]
fn cat() {
    let s = Session::new();
    fs::write(s.path("a"), "one").unwrap();
    fs::write(s.path("b"), "two").unwrap();
    assert_eq!(s.run("cat", &[], "stdin").out, "stdin");
    assert_eq!(s.run("cat", &["a", "-", "b"], "+").out, "one+two");
    s.fail("cat", &["missing"]);
    s.fail("cat", &["."]);
}
#[test]
fn ls() {
    let s = Session::new();
    fs::create_dir(s.path("a")).unwrap();
    fs::write(s.path(".hidden"), "hi").unwrap();
    fs::write(s.path("run"), "123").unwrap();
    fs::set_permissions(s.path("run"), fs::Permissions::from_mode(0o751)).unwrap();
    symlink("run", s.path("link")).unwrap();
    assert_eq!(s.ok("ls", &[]), "a\nlink\nrun\n");
    assert_eq!(s.ok("ls", &["-a"]), ".\n..\n.hidden\na\nlink\nrun\n");
    assert_eq!(s.ok("ls", &["-F"]), "a/\nlink@\nrun*\n");
    let out = s.ok("ls", &["-laF"]);
    assert_eq!(
        s.ok("ls", &["-laF", "a"]),
        s.ok("ls", &["-l", "-a", "-F", "a"])
    );
    assert!(
        out.contains(".hidden")
            && out.contains("a/")
            && out.contains("link@ -> run")
            && out.contains("-rwxr-x--x")
            && out.contains("run*")
    );
    s.fail("ls", &["-z"]);
    s.fail("ls", &["missing"]);
}

#[test]
fn ls_long_listing() {
    use std::os::unix::fs::MetadataExt;
    let s = Session::new();
    fs::create_dir(s.path("dir")).unwrap();
    assert_eq!(s.ok("ls", &["-l", "dir"]), "total 0\n");

    let file = s.path("dir/notes");
    fs::write(&file, "abc").unwrap();
    fs::write(s.path("dir/.hidden"), "hidden").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o640)).unwrap();
    let info = file.metadata().unwrap();
    let listing = s.ok("ls", &["-l", "dir"]);
    let mut lines = listing.lines();
    assert_eq!(
        lines.next().unwrap(),
        format!("total {}", info.blocks().div_ceil(2))
    );
    let entry = lines.next().unwrap();
    assert!(entry.starts_with(&format!("-rw-r----- 1 {} {} ", info.uid(), info.gid())));
    assert_eq!(entry.split_whitespace().nth(4), Some("3"));
    assert!(entry.ends_with(" notes"));
    assert_eq!(lines.next(), None);

    symlink("dir", s.path("link")).unwrap();
    assert_eq!(s.ok("ls", &["link"]), "notes\n");
    assert_eq!(s.ok("ls", &["-F", "link"]), "link@\n");
    let link = s.ok("ls", &["-l", "link"]);
    assert!(link.starts_with('l') && link.ends_with(" link -> dir\n"));
}

#[test]
#[ignore = "waiting for crates/utilities/src/bin/cp.rs"]
fn cp() {
    let s = Session::new();
    fs::create_dir(s.path("dir")).unwrap();
    fs::write(s.path("dir/a"), [0, 255]).unwrap();
    fs::hard_link(s.path("dir/a"), s.path("alias")).unwrap();
    s.fail("cp", &["dir/a", "alias"]);
    s.fail("cp", &["dir", "dst"]);
    s.fail("cp", &["-r", "dir", "dir/nested"]);
    s.ok("cp", &["-r", "dir", "dst"]);
    assert_eq!(fs::read(s.path("dst/a")).unwrap(), [0, 255]);
    fs::write(s.path("dir/a"), "new").unwrap();
    s.ok("cp", &["dir/a", "dst"]);
    assert_eq!(fs::read(s.path("dst/a")).unwrap(), b"new");
    s.fail("cp", &["missing", "dst"]);
    s.fail("cp", &[]);
}
#[test]
#[ignore = "waiting for crates/utilities/src/bin/mv.rs"]
fn mv() {
    let s = Session::new();
    fs::create_dir(s.path("dir")).unwrap();
    fs::write(s.path("a"), "x").unwrap();
    s.ok("mv", &["a", "dir"]);
    s.ok("mv", &["dir", "renamed"]);
    assert!(!s.path("a").exists());
    assert_eq!(fs::read(s.path("renamed/a")).unwrap(), b"x");
    s.fail("mv", &["missing", "b"]);
    s.fail("mv", &[]);
}
#[test]
#[ignore = "waiting for crates/utilities/src/bin/rm.rs"]
fn rm() {
    let s = Session::new();
    fs::create_dir(s.path("dir")).unwrap();
    fs::write(s.path("dir/f"), "x").unwrap();
    symlink("dir", s.path("link")).unwrap();
    s.ok("rm", &["-r", "link"]);
    assert!(s.path("dir/f").exists());
    s.fail("rm", &["dir"]);
    s.ok("rm", &["-r", "dir"]);
    assert!(!s.path("dir").exists());
    s.fail("rm", &["missing"]);
    s.fail("rm", &[]);
}

#[test]
fn flags() {
    let args = ["-la".into(), "-F".into(), "--".into(), "-dir".into()];
    let (flags, paths) = utilities::flags(&args, "laF").unwrap();
    assert_eq!(flags, "laF");
    assert_eq!(paths, &args[3..]);
    assert!(utilities::flags(&["-z".into()], "r").is_err());
}
