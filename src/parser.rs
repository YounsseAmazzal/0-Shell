#[derive(Default)]
pub struct Command {
    pub name: String,
    pub args: Vec<String>,
    pub redirects: Vec<(Redirect, String)>,
}

pub enum Redirect {
    Input,
    Output,
    Append,
}

enum Token {
    Word(String),
    Pipe,
    End,
    Redirect(Redirect),
}

// Quotes keep spaces and operators inside the same argument, even for "".
fn tokens(line: &str) -> Result<Vec<Token>, &'static str> {
    let mut tokens = Vec::new();
    let mut chars = line.chars().peekable();
    let mut word: Option<String> = None;
    let mut quoted = false;

    while let Some(c) = chars.next() {
        if c == '\0' {
            return Err("unexpected NUL");
        }
        if c == '"' {
            quoted = !quoted;
            word.get_or_insert_default();
        } else if quoted {
            let text = word.get_or_insert_default();
            if c == '\\' && matches!(chars.peek(), Some('"' | '\\')) {
                text.push(chars.next().unwrap());
            } else {
                text.push(c);
            }
        } else if c.is_whitespace() || "|;<>".contains(c) {
            if let Some(text) = word.take() {
                tokens.push(Token::Word(text));
            }
            match c {
                '|' => tokens.push(Token::Pipe),
                ';' => tokens.push(Token::End),
                '<' => tokens.push(Token::Redirect(Redirect::Input)),
                '>' if chars.next_if_eq(&'>').is_some() => {
                    tokens.push(Token::Redirect(Redirect::Append))
                }
                '>' => tokens.push(Token::Redirect(Redirect::Output)),
                _ => continue,
            }
        } else if c == '&' || c == '\'' {
            return Err("unsupported operator or single quote");
        } else {
            word.get_or_insert_default().push(c);
        }
    }
    if quoted {
        return Err("unclosed double quote");
    }
    if let Some(text) = word {
        tokens.push(Token::Word(text));
    }
    Ok(tokens)
}

// A line contains pipelines separated by ';'. Each pipeline contains commands.
pub fn parse(line: &str) -> Result<Vec<Vec<Command>>, &'static str> {
    let mut tokens = tokens(line)?.into_iter().peekable();
    let mut pipelines = Vec::new();
    let mut pipeline = Vec::new();
    let mut cmd = Command::default();

    while let Some(token) = tokens.next() {
        match token {
            Token::Word(word) if cmd.name.is_empty() => {
                if word.is_empty() {
                    return Err("empty command");
                }
                cmd.name = word;
            }
            Token::Word(word) => cmd.args.push(word),
            Token::Pipe => {
                if cmd.name.is_empty() || tokens.peek().is_none() {
                    return Err("unexpected '|'");
                }
                pipeline.push(cmd);
                cmd = Command::default();
            }
            Token::End => {
                if cmd.name.is_empty() {
                    return Err("unexpected ';'");
                }
                pipeline.push(cmd);
                pipelines.push(pipeline);
                cmd = Command::default();
                pipeline = Vec::new();
            }
            Token::Redirect(kind) => {
                let Some(Token::Word(path)) = tokens.next() else {
                    return Err("missing file after redirect");
                };
                cmd.redirects.push((kind, path));
            }
        }
    }
    if !cmd.name.is_empty() {
        pipeline.push(cmd);
        pipelines.push(pipeline);
    } else if !cmd.redirects.is_empty() {
        return Err("missing command");
    }
    Ok(pipelines)
}
