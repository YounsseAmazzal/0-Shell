mod common;
const BINARY: &str = env!("CARGO_BIN_EXE_0-shell");
use common::{Output, Session};
use std::fs;

impl Session {
    fn shell(&self, line: &str) -> Output {
        self.run("0-shell", &[], line)
    }
}

#[test]
fn words_and_quotes() {
    let s = Session::new();
    let r = s.shell(
        r#"
        echo    "hello world" "" "a|b;c"    end
        echo é"a |"b>>log;cat log
        echo "say \"hi\""
    "#,
    );
    assert_eq!(r.err, "");
    assert_eq!(r.out, "hello world  a|b;c end\néa |b\nsay \"hi\"\n");
}

#[test]
fn syntax_errors_cancel_the_whole_line() {
    let s = Session::new();
    for bad in [
        "| ls",
        "ls |",
        "ls >",
        "cat <",
        "cat || cat",
        ";",
        "a;;b",
        "a ; ; b",
        "a |; b",
        ">log",
        "cat >> | cat",
        "cat <<f",
        "\"\"",
        "a && b",
        "echo \"bad",
        "echo 'bad'",
        "echo \0",
        "cat | >out",
    ] {
        let r = s.shell(&format!("echo skipped; {bad}\necho ok"));
        assert!(r.err.contains("syntax error"), "{bad}: {}", r.err);
        assert_eq!(r.out, "ok\n", "{bad}");
    }
}

#[test]
fn pipelines_and_redirects() {
    let s = Session::new();
    let r = s.shell("echo old>in;echo one>in;echo two>>in\n<in cat|cat|cat>out;cat out;");
    assert_eq!(r.err, "");
    assert_eq!(r.out, "one\ntwo\n");
    assert_eq!(fs::read_to_string(s.path("out")).unwrap(), r.out);
    let r = s.shell("echo skipped <missing >never; exit <missing; echo survived");
    assert!(!s.path("never").exists());
    assert_eq!(r.out, "survived\n");
    assert!(r.err.contains("missing"));
    assert_eq!(s.shell("cat <missing").code, 1);
    assert_eq!(s.shell("cat\nleftover\n").out, "leftover\n");
}

#[test]
fn parent_state() {
    let s = Session::new();
    fs::create_dir(s.path("demo")).unwrap();
    let r = s.shell("cd demo; pwd; cd; pwd; exit 23; echo skipped");
    assert_eq!(r.code, 23);
    assert_eq!(
        r.out,
        format!("{}\n{}\n", s.path("demo").display(), s.0.path().display())
    );
    assert!(s.shell("cd a b").err.contains("too many"));
    assert_eq!(
        s.shell("cd demo <missing; pwd").out,
        format!("{}\n", s.0.path().display())
    );
}

#[test]
fn only_local_commands_and_last_status() {
    let s = Session::new();
    for name in ["/bin/sh", "sh", "bash", "./cat", "../ls", "unknown"] {
        let r = s.shell(name);
        assert_eq!(r.code, 127);
        assert_eq!(r.err, format!("Command '{name}' not found\n"));
    }
    assert_eq!(s.shell("unknown | cat; exit").code, 0);
    assert_eq!(s.shell("echo hi | unknown; exit").code, 127);
    assert_eq!(s.shell("cat missing; exit").code, 1);
    assert_eq!(s.shell("ls |").code, 2);
}

#[test]
fn large_pipeline() {
    let s = Session::new();
    let data: Vec<u8> = (0..=255).cycle().take(1_000_000).collect();
    fs::write(s.path("in"), &data).unwrap();
    let r = s.shell(&format!("cat <in {} >out", "|cat".repeat(12)));
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(fs::read(s.path("out")).unwrap() == data);
}
