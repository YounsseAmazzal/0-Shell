use ast::Redirect;

pub enum Token {
    Word(String),
    Pipe,
    End,
    Redirect(Redirect),
}

// Quotes keep spaces and operators inside the same argument, even for "".
pub fn tokens(line: &str) -> Result<Vec<Token>, &'static str> {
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
