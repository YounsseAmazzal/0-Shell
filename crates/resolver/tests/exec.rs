use resolver::*;
#[test]
fn no_fallback() {
    for s in ["/bin/sh", "sh", "bash", "../ls", "./cat", "unknown"] {
        assert!(executable(s).is_err());
    }
}
#[test]
fn vectors() {
    let mut c = ast::Command::new("echo");
    c.args = vec!["a b".into(), String::new()];
    let a = arguments(&c).unwrap();
    assert_eq!(a.len(), 3);
    assert_eq!(a[1].to_bytes(), b"a b");
    assert_eq!(a[2].to_bytes_with_nul(), [0]);
    assert!(
        environment()
            .unwrap()
            .iter()
            .any(|v| v.to_bytes().starts_with(b"CARGO="))
    );
}
