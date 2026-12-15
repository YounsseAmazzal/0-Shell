use ast::*;
#[test]
fn nested() {
    let mut c = Command::new("cat");
    c.redirects.push(Redirect::Append("out".into()));
    let s = Sequence(vec![
        Pipeline(vec![Command::new("pwd"), c]),
        Pipeline(vec![Command::new("exit")]),
    ]);
    assert_eq!(s.to_string(), "pwd | cat >> out; exit");
}
