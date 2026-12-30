# 0-Shell

A small Linux shell written in Rust. It currently runs four standalone programs,
`echo`, `pwd`, `cat` and `ls`. The built-ins are `cd` and `exit`.
The remaining programs are `cp`, `mv`, `rm` and `mkdir`.

## Run

Use Rust 2024 on Linux with `/proc` mounted. Build all binaries together so the
shell can find its utilities in the same directory.

```sh
cargo build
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
cd src; pwd
exit
```

Ctrl+C interrupts a running pipeline. Ctrl+D at an empty prompt exits.

## Read the code

- [main.rs](src/main.rs) reads one line and prints the next prompt.
- [parser.rs](src/parser.rs) splits words and operators, then checks the whole line.
- [executor.rs](src/executor.rs) handles built-ins and redirects.
- [process.rs](src/process.rs) connects pipes, calls `fork` and `execve`, and waits for each child.
- [src/bin](src/bin) contains one file per utility. [lib.rs](src/lib.rs) contains shared helpers.

The shell runs `cd` itself because a child can only change its own working directory.
The shell accepts only the listed names and looks for regular files beside its own
executable. It rejects symlinks and never searches `PATH`. Keep that directory
trusted because the shell assumes those files came from your build.

## Tests

```sh
cargo test
cargo test --test utilities ls
```

The [shell tests](tests/shell.rs) run command lines in temporary directories.
The [utility tests](tests/utilities.rs) run the programs directly.

When adding a utility, create `src/bin/<name>.rs`, add its name in `exec` in
[process.rs](src/process.rs),
and remove the corresponding `#[ignore]` in the utility tests.

## Reference

The parser draws on the sections about scanning and parsing in Robert Nystrom's
[*Crafting Interpreters*](https://craftinginterpreters.com/contents.html).
