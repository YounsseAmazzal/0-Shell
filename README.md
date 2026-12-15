# 0-Shell

0-Shell is a small Linux shell written in Rust. It parses command lines, connects foreground processes with Unix pipes, and ships with eight standalone utilities. Try `echo "hello" | cat | cat`: three processes run concurrently, and the last one prints `hello`.

I used Robert Nystrom’s [*Crafting Interpreters*](https://craftinginterpreters.com/contents.html) as my main guide to designing the shell’s language processing. [See the sections I used](#how-i-used-crafting-interpreters) and how they shaped the Rust implementation.

## Build and run

Use Linux with `/proc` mounted, a native linker, and [Rust with Cargo](https://rustup.rs/) (Rust 2024 edition, tested with 1.90.0). GNU Make is optional. Run from the repository root:

```sh
make build
make run
```

With Cargo alone:

```sh
cargo build --workspace
./target/debug/0-shell
```

Build the **whole workspace** first. A shell-only build may leave the utility executables missing. If you move the installation, keep all nine binaries in one trusted directory.

### First session

Start in a writable directory where `demo` does not already exist. Enter each line at the shell prompt:

```sh
mkdir demo; cd demo; pwd
echo "Hello World" > hello.txt
echo "Second line" >> hello.txt
cat < hello.txt | cat | cat > copy.txt
cat copy.txt
cp hello.txt backup.txt
mv backup.txt renamed.txt
ls -laF
rm renamed.txt
cd ..
```

`cat copy.txt` prints both lines. The two text files stay in `demo/`. To remove the example directory and its contents, run `rm -r demo` from its parent.

Use **↑/↓** for history, **Ctrl+C** to cancel input or interrupt the foreground pipeline, and **Ctrl+D** at an empty prompt to exit. Interactive history is stored in `~/.0-shell_history`. Noninteractive input runs one line at a time without prompts.

## Command reference

### Parent built-ins

| Command | Behavior |
| --- | --- |
| `cd [directory]` | Change the shell's working directory. With no argument, use `$HOME`. |
| `exit [status]` | Stop the session with the given numeric status or the previous status. |
| `clear` | Write the terminal clear-screen and cursor-home escape sequences. |

`fork` gives a child its own working directory state. A child calling `cd` would leave the parent in its old directory. Likewise, `exit` in a child would end only that child. These built-ins run in the shell and are rejected inside pipelines.

### Standalone utilities

| Command | Behavior |
| --- | --- |
| `echo [-n] [word ...]` | Print arguments separated by spaces. `-n` omits the final newline. |
| `pwd` | Print the actual working directory. |
| `ls [-laF] [path ...]` | Sort entries by name. `-l` shows mode, links, numeric UID/GID, size and local modification time. `-a` includes hidden entries. `-F` marks directories, executables, symlinks and other types. |
| `cat [file ...]` | Stream files in order. With no file, or for `-`, read standard input. |
| `cp [-r] source ... destination` | Copy files, or trees with `-r`. Refuse same-file copies and directory copies into themselves. |
| `mv source ... destination` | Rename or move files and directories. Multiple sources require a destination directory. |
| `mkdir directory ...` | Create directories and report existing or invalid paths. |
| `rm [-r] path ...` | Remove files or recursively remove directories with `-r`. |

## Syntax and status

| Example | Meaning |
| --- | --- |
| `echo "a b" "" "x;y"` | Preserve spaces, empty arguments and quoted operators. |
| `echo first; echo second` | Run pipelines in order, continuing after failures. |
| `ls -l \| cat` | Connect the first stage's stdout to the next stage's stdin. |
| `cat < input > output` | Read an existing file and create or truncate another. |
| `echo next >> output` | Create or append to a file. |
| `echo $HOME ${USER} $PWD` | Expand environment variables. A leading `~` or `~/` uses the home directory. |
| `unknown; echo $?` | Print `127`, the previous command's status. |

The whole line is parsed before any command runs. A malformed line such as `mkdir demo; ls |` reports a syntax error without creating `demo`. Expansion happens **per pipeline**, so `cd demo; echo $PWD` sees the new directory. A pipeline returns its final stage's status after every child has been waited for.

| Status | Meaning |
| --- | --- |
| `0` | Success |
| `1` | Utility, redirection or execution failure |
| `2` | Invalid syntax or nonnumeric exit argument |
| `126` / `127` | Utility rejected or not executable / command not found |
| `128 + signal` | Signal termination, e.g. `130` for SIGINT |

## Architecture

```text
input → lexer → tokens → parser → AST → resolver → executor
                                                   ├─ parent built-in
                                                   └─ fork → child: dup2 → execve
                                                          → parent: waitpid
```

| Crate | Responsibility |
| --- | --- |
| [shell](crates/shell/src/main.rs) | Read commands interactively or in batches and manage history. |
| [lexer](crates/lexer/src/lib.rs) | Scan words and operators with source byte offsets. |
| [parser](crates/parser/src/lib.rs) | Validate the line and group pipes more tightly than semicolons. |
| [ast](crates/ast/src/lib.rs) | Represent a sequence of pipelines, each with commands, arguments and ordered redirects. |
| [resolver](crates/resolver/src/lib.rs) | Expand words, prepare `argv` and `envp`, and validate local executables. |
| [executor](crates/executor/src/process.rs) | Run built-ins, manage descriptors and process groups, reap children and return status. |
| [utilities](crates/utilities/src/lib.rs) | Share file and argument handling across the [eight standalone binaries](crates/utilities/src/bin). |

### Lookup and execution

The resolver accepts just the eight utility names. It looks beside the current executable, never searches `PATH`, and rejects explicit paths, symlinks and mismatched ELF utility markers. On Linux the child calls `execve` via `/proc/self/fd/N` for the file the resolver opened. The marker distinguishes project binaries from accidental substitutions; it is not a cryptographic signature. Keep the installation directory trusted.

The single-threaded executor creates pipes incrementally with `pipe2` and `O_CLOEXEC`. Each child connects its pipe ends with `dup2`, then applies file redirections in source order. Explicit redirections override pipe defaults. File opens use Rust's Unix file APIs with normal `umask` handling. Failed opens stop that stage before `execve`. Owned descriptors close when dropped, and the parent carries only the next read end forward.

In a controlling terminal, children join a foreground process group using `setpgid`. A synchronization pipe keeps them from reading the terminal before `tcsetpgrp` hands it over. The parent ignores SIGINT while the children restore its default disposition. After `waitpid` reaps every stage, the shell takes back the terminal. A partial launch failure terminates and waits for children that already started.

## Testing

```sh
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

`make test` runs the workspace suite. Use `make test-lex`, `make test-ast`, `make test-parse`, `make test-resolve` or `make test-exec` for focused checks. `make clean` removes workspace build artifacts.

The [utility tests](tests/utilities.rs) invoke each executable directly. [Workflow tests](tests/workflows.rs) run the compiled shell in temporary directories and check files, errors, statuses, descriptor exhaustion and a 2 MB transfer through 21 stages. The [terminal test](tests/terminal.rs) uses a Linux PTY and `/proc` to verify foreground ownership, Ctrl+C, Ctrl+D, child cleanup and stable descriptor counts. Run `cargo test -p shell -p utilities` to build both sets of binaries for these tests.

## Scope

This is the command language described in the [project specification](docs/subject.md), with selected extensions. Input is UTF-8, one command line at a time. Single quotes, `&&`, `||`, background jobs, job control, glob expansion, command substitution and stderr redirects are outside the supported grammar. Utility flags are limited to the options above. Cross-device moves refuse existing targets. Command lookup restricts programs, not filesystem access.

## How I used Crafting Interpreters

I adapted the ideas in chapters 4–7 of Robert Nystrom’s [*Crafting Interpreters*](https://craftinginterpreters.com/contents.html) to a Unix shell. The links below point to the exact sections of the online edition.

| Book section | How I applied it in 0-Shell |
| --- | --- |
| [§4.2 Lexemes and Tokens](https://craftinginterpreters.com/scanning.html#lexemes-and-tokens) | The [lexer](crates/lexer/src/lib.rs) records each token’s kind and byte offset so an error can point back to the input. |
| [§4.5 Recognizing Lexemes](https://craftinginterpreters.com/scanning.html#recognizing-lexemes) | The lexer looks ahead to distinguish `>` from `>>` and treats operators inside double quotes as text. |
| [§5.2 Implementing Syntax Trees](https://craftinginterpreters.com/representing-code.html#implementing-syntax-trees) | The [AST](crates/ast/src/lib.rs) uses Rust structs and enums to represent sequences, pipelines, commands and redirections. |
| [§6.1 Ambiguity and the Parsing Game](https://craftinginterpreters.com/parsing-expressions.html#ambiguity-and-the-parsing-game) | The [parser](crates/parser/src/lib.rs) groups pipelines before sequences. In `echo one; echo two \| cat`, only the second `echo` feeds `cat`. |
| [§6.3 Syntax Errors](https://craftinginterpreters.com/parsing-expressions.html#syntax-errors) | The parser checks the whole line before execution. A trailing pipe in `mkdir demo; cat \|` prevents `mkdir` from running. |
| [§7.2 Evaluating Expressions](https://craftinginterpreters.com/evaluating-expressions.html#evaluating-expressions) | The [executor](crates/executor/src/lib.rs) walks the parsed sequence one pipeline at a time. In `unknown; echo $?`, the second command sees the first command’s actual exit status. |
