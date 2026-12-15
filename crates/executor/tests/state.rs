use ast::{Command, Pipeline, Redirect, Sequence};
use executor::Shell;
#[test]
fn failed_redirect_prevents_exit() {
    let mut c = Command::new("exit");
    c.redirects
        .push(Redirect::Input("/dev/null/missing".into()));
    let mut shell = Shell::default();
    shell.execute(Sequence(vec![Pipeline(vec![c])]));
    assert!(!shell.exiting);
    assert_ne!(shell.status, 0);
}
