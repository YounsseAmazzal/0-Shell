//! Scanner for the 0-Shell command language.
use std::fmt;

/// A quoted or unquoted word, or a shell operator.
#[derive(Debug, PartialEq)]
pub enum Kind {
    Word(String),
    Pipe,
    Input,
    Output,
    Append,
    Semi,
}

/// Byte offsets refer to the original UTF-8 line.
#[derive(Debug, PartialEq)]
pub struct Token {
    pub kind: Kind,
    pub offset: usize,
}

/// A lexical fault, including the opening position of an unfinished quote.
#[derive(Debug, PartialEq)]
pub struct LexError {
    pub offset: usize,
    pub message: &'static str,
}
impl fmt::Display for LexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at byte {}", self.message, self.offset)
    }
}
impl std::error::Error for LexError {}

/// Scan a line, concatenating adjacent quoted and unquoted word fragments.
pub fn scan(line: &str) -> Result<Vec<Token>, LexError> {
    let mut chars = line.char_indices().peekable();
    let mut tokens = Vec::new();
    let mut word: Option<(usize, String)> = None;
    let mut quote = None;
    let flush = |word: &mut Option<(usize, String)>, tokens: &mut Vec<Token>| {
        if let Some((offset, s)) = word.take() {
            tokens.push(Token {
                kind: Kind::Word(s),
                offset,
            });
        }
    };
    while let Some((offset, ch)) = chars.next() {
        if ch == '\0' {
            return Err(LexError {
                offset,
                message: "NUL in input",
            });
        }
        if ch == '"' {
            word.get_or_insert_with(|| (offset, String::new()));
            quote = if quote.is_some() { None } else { Some(offset) };
        } else if quote.is_some() {
            let c = if ch == '\\' {
                chars
                    .next_if(|(_, c)| matches!(c, '"' | '\\'))
                    .map_or(ch, |(_, c)| c)
            } else {
                ch
            };
            if let Some((_, s)) = &mut word {
                s.push(c);
            }
        } else if ch.is_whitespace() || "|<>;".contains(ch) {
            flush(&mut word, &mut tokens);
            let kind = match ch {
                '|' => Kind::Pipe,
                '<' => Kind::Input,
                ';' => Kind::Semi,
                '>' if chars.next_if(|(_, c)| *c == '>').is_some() => Kind::Append,
                '>' => Kind::Output,
                _ => continue,
            };
            tokens.push(Token { kind, offset });
        } else if matches!(ch, '&' | '\'') {
            return Err(LexError {
                offset,
                message: "unsupported operator or single quote",
            });
        } else {
            word.get_or_insert_with(|| (offset, String::new()))
                .1
                .push(ch);
        }
    }
    if let Some(offset) = quote {
        return Err(LexError {
            offset,
            message: "unclosed double quote",
        });
    }
    flush(&mut word, &mut tokens);
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::{Kind::*, *};
    fn w(s: &str) -> Kind {
        Word(s.into())
    }
    fn kinds(s: &str) -> Vec<Kind> {
        scan(s).unwrap().into_iter().map(|t| t.kind).collect()
    }
    #[test]
    fn simple_word() {
        assert_eq!(kinds("echo"), [w("echo")]);
    }
    #[test]
    fn two_words() {
        assert_eq!(kinds("echo hello"), [w("echo"), w("hello")]);
    }
    #[test]
    fn pipes() {
        assert_eq!(kinds("ls | grep foo"), [w("ls"), Pipe, w("grep"), w("foo")]);
    }
    #[test]
    fn redirects() {
        assert_eq!(
            kinds("cat < in > out"),
            [w("cat"), Input, w("in"), Output, w("out")]
        );
    }
    #[test]
    fn append_redirect() {
        assert_eq!(
            kinds("echo hi >> log"),
            [w("echo"), w("hi"), Append, w("log")]
        );
    }
    #[test]
    fn semicolons() {
        assert_eq!(kinds("cd /; ls"), [w("cd"), w("/"), Semi, w("ls")]);
    }
    #[test]
    fn double_semicolon() {
        assert_eq!(kinds("echo ;;"), [w("echo"), Semi, Semi]);
    }
    #[test]
    fn spaced_semicolons() {
        assert_eq!(kinds("echo ; ;"), [w("echo"), Semi, Semi]);
    }
    #[test]
    fn quoted_semicolons() {
        assert_eq!(kinds("echo \";;\""), [w("echo"), w(";;")]);
    }
    #[test]
    fn double_quotes() {
        assert_eq!(kinds("echo \"hello world\""), [w("echo"), w("hello world")]);
    }
    #[test]
    fn single_quotes() {
        assert!(scan("echo 'hello world'").is_err());
    }
    #[test]
    fn empty_quotes() {
        assert_eq!(kinds("echo \"\""), [w("echo"), w("")]);
    }
    #[test]
    fn and_or() {
        assert!(scan("make && test || clean").is_err());
        assert_eq!(kinds("||"), [Pipe, Pipe]);
    }
    #[test]
    fn extra_spaces() {
        assert_eq!(kinds("  echo    hello  "), [w("echo"), w("hello")]);
    }
}
