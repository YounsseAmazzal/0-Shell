mod executor;
mod parser;
mod process;

use std::io::{self, IsTerminal, Write};

// Read one line without taking any of the input that a child like cat may need.
fn read_line() -> io::Result<Option<String>> {
    let mut line = Vec::new();
    let mut byte = [0];
    loop {
        if nix::unistd::read(io::stdin(), &mut byte)? == 0 {
            if line.is_empty() {
                return Ok(None);
            }
            break;
        }
        if byte[0] == b'\n' {
            break;
        }
        line.push(byte[0]);
    }
    Ok(Some(String::from_utf8_lossy(&line).into_owned()))
}

fn main() -> io::Result<()> {
    process::init_signals()?;
    let interactive = io::stdin().is_terminal();
    let mut status = 0;
    loop {
        if interactive {
            print!("$ ");
            io::stdout().flush()?;
        }
        let line = match read_line() {
            Ok(Some(line)) => line,
            Ok(None) => break,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {
                println!();
                status = 130;
                continue;
            }
            Err(e) => return Err(e),
        };
        match parser::parse(&line) {
            Ok(pipelines) => {
                for pipeline in pipelines {
                    status = executor::run(&pipeline, status).unwrap_or_else(|e| {
                        eprintln!("0-shell: {e}");
                        1
                    });
                    if interactive && status == 130 {
                        println!();
                    }
                }
            }
            Err(error) => {
                eprintln!("0-shell: syntax error: {error}");
                status = 2;
            }
        }
    }
    std::process::exit(status);
}
