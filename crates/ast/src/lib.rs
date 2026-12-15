//! Representation shared by the parser, resolver and executor.
use std::fmt;

/// A command line runs each pipeline in order.
#[derive(Debug, Default, PartialEq)]
pub struct Sequence(pub Vec<Pipeline>);

/// Stages connected by pipes, including the single-command case.
#[derive(Debug, Default, PartialEq)]
pub struct Pipeline(pub Vec<Command>);

/// Redirections are applied in source order.
#[derive(Debug, PartialEq)]
pub enum Redirect {
    Input(String),
    Output(String),
    Append(String),
}

/// One stage, before expansion and executable lookup.
#[derive(Debug, Default, PartialEq)]
pub struct Command {
    pub name: String,
    pub args: Vec<String>,
    pub redirects: Vec<Redirect>,
}

impl Command {
    /// Construct a simple command without arguments or redirects.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }
}

impl fmt::Display for Command {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name)?;
        for a in &self.args {
            write!(f, " {a}")?;
        }
        for r in &self.redirects {
            match r {
                Redirect::Input(p) => write!(f, " < {p}")?,
                Redirect::Output(p) => write!(f, " > {p}")?,
                Redirect::Append(p) => write!(f, " >> {p}")?,
            }
        }
        Ok(())
    }
}

impl fmt::Display for Sequence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, p) in self.0.iter().enumerate() {
            if i > 0 {
                write!(f, "; ")?;
            }
            for (j, c) in p.0.iter().enumerate() {
                if j > 0 {
                    write!(f, " | ")?;
                }
                write!(f, "{c}")?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn simple_command() {
        let mut c = Command::new("echo");
        c.args.push("hello".into());
        assert_eq!(c.to_string(), "echo hello");
    }
    #[test]
    fn command_with_redirects() {
        let mut c = Command::new("cat");
        c.redirects = vec![
            Redirect::Input("in".into()),
            Redirect::Output("out".into()),
            Redirect::Append("log".into()),
        ];
        assert_eq!(c.to_string(), "cat < in > out >> log");
    }
    #[test]
    fn pipeline_display() {
        let s = Sequence(vec![Pipeline(vec![
            Command::new("ls"),
            Command::new("grep"),
        ])]);
        assert_eq!(s.to_string(), "ls | grep");
    }
}
