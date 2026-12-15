use lexer::{Kind, scan};
#[test]
fn offsets() {
    let t = scan("é\"a |\"b>>log;pwd").unwrap();
    assert_eq!(t[0].kind, Kind::Word("éa |b".into()));
    assert_eq!(t[1].offset, 8);
    assert_eq!(t[1].kind, Kind::Append);
}
#[test]
fn invalid() {
    assert_eq!(scan("echo \"bad").unwrap_err().offset, 5);
    assert!(scan("\0").is_err());
    assert!(scan(" \t").unwrap().is_empty());
}
