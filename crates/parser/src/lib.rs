use ast::Command;
use lexer::{Token, tokens};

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
