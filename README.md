# 0-Shell

A small Linux shell written in Rust. It currently runs four standalone programs,
`echo`, `pwd`, `cat` and `ls`. The built-ins are `cd` and `exit`.
The remaining programs are `cp`, `mv`, `rm` and `mkdir`.

## Run

Use Rust 2024 on Linux with `/proc` mounted. Build all binaries together so the
shell can find its utilities in the same directory.

```sh
cargo build --workspace
./target/debug/0-shell
```

Try these commands at the prompt.

```sh
pwd
echo "hello world" | cat | cat
ls -laF
echo first > example.txt
echo second >> example.txt
cat < example.txt
cd crates; pwd
exit
```

Ctrl+C interrupts a running pipeline. Ctrl+D at an empty prompt exits.

## Read the code

The [shell](crates/shell/src/main.rs) reads a line and passes it to the parser.

- [lexer](crates/lexer/src/lib.rs) splits the input into words and operators.
- [parser](crates/parser/src/lib.rs) checks the syntax and builds pipelines.
- [ast](crates/ast/src/lib.rs) defines commands and redirections.
- [resolver](crates/resolver/src/lib.rs) finds executables and prepares their arguments and environment.
- [executor](crates/executor/src/lib.rs) handles built-ins and redirections. Its [process module](crates/executor/src/process.rs) runs pipelines and waits for children.
- [utilities](crates/utilities/src/bin) contains one file per utility and uses [shared helpers](crates/utilities/src/lib.rs).

The shell runs `cd` itself because a child can only change its own working directory.
The shell accepts only the listed names and looks for regular files beside its own
executable. It rejects symlinks and never searches `PATH`. Keep that directory
trusted because the shell assumes those files came from your build.

## Tests

```sh
cargo test --workspace
cargo test -p utilities --test utilities ls
```

The [shell tests](tests/shell.rs) run command lines in temporary directories.
The [utility tests](tests/utilities.rs) run the programs directly.

When adding a utility, create `crates/utilities/src/bin/<name>.rs`, add its name
to `executable` in the [resolver](crates/resolver/src/lib.rs), and remove the
corresponding `#[ignore]` in the utility tests.

## Reference

The parser draws on the sections about scanning and parsing in Robert Nystrom's
[*Crafting Interpreters*](https://craftinginterpreters.com/contents.html).
