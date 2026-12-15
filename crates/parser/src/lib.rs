//! Grammar: sequence = pipeline (';' pipeline)* ';'?; pipeline = command ('|' command)*.
use ast::{Command, Pipeline, Redirect, Sequence};
use lexer::{Kind, LexError, Token, scan};
use std::fmt;

/// The scanner or parser rejected a complete input line.
#[derive(Debug)]
pub enum Error {
    Lex(LexError),
    Syntax { offset: usize, near: String },
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lex(e) => e.fmt(f),
            Self::Syntax { offset, near } => {
                write!(f, "syntax error near `{near}' at byte {offset}")
            }
        }
    }
}
impl std::error::Error for Error {}

/// Parse the whole line before allowing execution. Blank lines are no-ops.
pub fn parse(line: &str) -> Result<Sequence, Error> {
    let mut tokens = scan(line).map_err(Error::Lex)?.into_iter().peekable();
    let mut sequence = Sequence::default();
    let mut pipeline = Pipeline::default();
    let mut cmd = Command::default();
    while let Some(Token { kind, offset }) = tokens.next() {
        let syntax = || Error::Syntax {
            offset,
            near: line[offset..]
                .chars()
                .next()
                .unwrap_or_default()
                .to_string(),
        };
        match kind {
            Kind::Word(w) if cmd.name.is_empty() => {
                if w.is_empty() {
                    return Err(syntax());
                }
                cmd.name = w;
            }
            Kind::Word(w) => cmd.args.push(w),
            Kind::Input | Kind::Output | Kind::Append => {
                let Some(Token {
                    kind: Kind::Word(path),
                    ..
                }) = tokens.next()
                else {
                    return Err(syntax());
                };
                cmd.redirects.push(match kind {
                    Kind::Input => Redirect::Input(path),
                    Kind::Output => Redirect::Output(path),
                    _ => Redirect::Append(path),
                });
            }
            Kind::Pipe | Kind::Semi => {
                if cmd.name.is_empty() || (kind == Kind::Pipe && tokens.peek().is_none()) {
                    return Err(syntax());
                }
                pipeline.0.push(std::mem::take(&mut cmd));
                if kind == Kind::Semi {
                    sequence.0.push(std::mem::take(&mut pipeline));
                }
            }
        }
    }
    if !cmd.name.is_empty() {
        pipeline.0.push(cmd);
        sequence.0.push(pipeline);
    } else if !cmd.redirects.is_empty() {
        return Err(Error::Syntax {
            offset: line.len(),
            near: "end of line".into(),
        });
    }
    Ok(sequence)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn simple_command() {
        assert_eq!(parse("echo hello").unwrap().to_string(), "echo hello");
    }
    #[test]
    fn command_with_flags() {
        assert_eq!(parse("ls -la /tmp").unwrap().to_string(), "ls -la /tmp");
    }
    #[test]
    fn pipeline() {
        assert_eq!(parse("ls | grep foo").unwrap().0[0].0.len(), 2);
    }
    #[test]
    fn sequence() {
        assert_eq!(parse("cd /; ls").unwrap().0.len(), 2);
    }
    #[test]
    fn redirect_in() {
        assert_eq!(
            parse("cat < file.txt").unwrap().0[0].0[0].redirects,
            [Redirect::Input("file.txt".into())]
        );
    }
    #[test]
    fn redirect_out() {
        assert_eq!(
            parse("echo hi > out.txt").unwrap().0[0].0[0].redirects,
            [Redirect::Output("out.txt".into())]
        );
    }
    #[test]
    fn redirect_append() {
        assert_eq!(
            parse("echo hi >> log.txt").unwrap().0[0].0[0].redirects,
            [Redirect::Append("log.txt".into())]
        );
    }
    #[test]
    fn empty_input() {
        assert!(parse("").unwrap().0.is_empty());
    }
    #[test]
    fn quoted_args() {
        assert_eq!(
            parse("echo \"hello world\" \"\"").unwrap().0[0].0[0].args,
            ["hello world", ""]
        );
    }
    #[test]
    fn mixed_pipes_and_sequence() {
        let s = parse("ls -la | grep foo; echo done").unwrap();
        assert_eq!(s.0.iter().map(|p| p.0.len()).collect::<Vec<_>>(), [2, 1]);
    }
}
