use parser::{Error, parse};
#[test]
fn malformed() {
    for s in [
        "| ls",
        "ls |",
        "ls >",
        "cat <",
        "echo hello || cat",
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
    ] {
        assert!(parse(s).is_err(), "{s}");
    }
    assert!(matches!(
        parse("ls |"),
        Err(Error::Syntax { offset: 3, .. })
    ));
}
#[test]
fn adjacent() {
    assert_eq!(
        parse("<in cat|cat|cat>out;echo hi>>log;")
            .unwrap()
            .to_string(),
        "cat < in | cat | cat > out; echo hi >> log"
    );
}
