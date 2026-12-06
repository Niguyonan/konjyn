# KONJYN

```
██╗  ██╗  ██████╗  ███╗   ██╗      ██╗ ██╗   ██╗ ███╗   ██╗
██║ ██╔╝ ██╔═══██╗ ████╗  ██║      ██║ ╚██╗ ██╔╝ ████╗  ██║
█████╔╝  ██║   ██║ ██╔██╗ ██║      ██║  ╚████╔╝  ██╔██╗ ██║
██╔═██╗  ██║   ██║ ██║╚██╗██║ ██   ██║   ╚██╔╝   ██║╚██╗██║
██║  ██╗ ╚██████╔╝ ██║ ╚████║ ╚█████╔╝    ██║    ██║ ╚████║
╚═╝  ╚═╝  ╚═════╝  ╚═╝  ╚═══╝  ╚════╝     ╚═╝    ╚═╝  ╚═══╝
```

Combo list toolkit — **made by njyn**.

A small, dependency-free Rust CLI for reshaping line-based lists. It ships
with a menu-driven terminal UI (and the ASCII wordmark above), plus scriptable
subcommands for when you would rather stay in the shell.

## What it does

| Operation | What it means |
| --- | --- |
| **split** | cut one list into balanced parts, or every N lines |
| **merge** | stack files (or a whole folder of `.txt`) into one |
| **resep** | rewrite the field separator (`:` → `\|`, tab, strip it, …) |
| **dedupe** | drop duplicate lines, or duplicate keys before a separator |
| **convert** | rewrite the first field between `email:pass` and `username:pass` |
| **shuffle** | randomize line order, with an optional reproducible seed |
| **stats** | line/unique/key counts, separator guess, length spread |
| **preview** | peek at the top of a list |

Everything is line oriented and byte safe, so the same commands fit delimited
dumps, CSVs, wordlists and plain text lists. Outputs default to a `combo_out/`
folder next to the input and never overwrite an existing file: collisions get
a `-1`, `-2`, … suffix. Outputs keep the input's line endings (LF or CRLF) and
every written line is newline-terminated.

## Build

```sh
cargo build --release
./target/release/konjyn
```

There are no external crates, so the build works offline. Tests:

```sh
cargo test
```

## Menu

Run `konjyn` with no arguments (or `konjyn menu`) and pick a number or key:

```
1 / s   split      cut one list into chunks
2 / m   merge      stack lists into one
3 / r   resep      rewrite the field separator
4 / d   dedupe     drop duplicate lines
5 / c   convert    email <-> username
6 / h   shuffle    randomize line order
7 / i   stats      inspect counts and quality
8 / p   preview    peek at the first lines
0 / q   quit
```

The menu remembers the last list you touched as the default for the next action.

## Commands

```sh
konjyn split <file> --parts 4            # 4 balanced files
konjyn split <file> --lines 1000         # one file per 1000 lines
konjyn merge a.txt b.txt --dedupe        # join and drop duplicates
konjyn merge some-folder/ --by key       # every .txt in the folder
konjyn resep <file> --from : --to '|'    # first separator on each line
konjyn resep <file> --from : --to '|' --all
konjyn resep <file> --from : --to=""     # remove the separator
konjyn dedupe <file> --by key --sep :
konjyn dedupe <file> --ignore-case
konjyn user <file>                       # alice@site.com:pw -> alice:pw
konjyn email <file> --domain site.com    # alice:pw -> alice@site.com:pw
konjyn email <file> --domain gmail       # preset -> alice@gmail.com:pw
konjyn domains                           # list presets + config path
konjyn domains add corp.example          # save a custom domain
konjyn shuffle <file> --seed 7
konjyn stats <file>
konjyn preview <file> -n 20
```

Useful flags:

- `--by key|line` — dedupe by the field before the separator instead of the
  whole line.
- `--sep C` — separator used by key mode; guessed from the file when omitted.
- `--ignore-case` — compare case-insensitively.
- `-o FILE` / `-o DIR` — explicit output file (or folder for split).
- `--domain D` — domain appended by `konjyn email` (accepts `site.com`,
  `@site.com`, or a preset label such as `gmail`); already-addressed first
  fields are left alone.
- `--seed N` — reproducible shuffle.
- Separators accept `\t` (tab) and `\s` (space). An empty `--to=""` strips the
  separator.
- `konjyn user` / `konjyn email` only rewrite lines that contain the separator;
  blank fields and lines without one pass through untouched.

Run `konjyn --help` for the full usage text.

## Email domains & config

`konjyn email` ships with the usual provider presets:

```
gmail.com       googlemail.com   hotmail.com     outlook.com
live.com        yahoo.com        ymail.com       icloud.com
aol.com         proton.me        protonmail.com  gmx.com
zoho.com        yandex.com       mail.ru         qq.com
163.com         126.com
```

Add your own with `konjyn domains add example.com`, or edit the config file
directly — one domain per line, `#` starts a comment, blanks are ignored:

- `$XDG_CONFIG_HOME/konjyn/domains.txt`
- otherwise `~/.config/konjyn/domains.txt` (`%APPDATA%\konjyn\domains.txt`
  on Windows)
- `KONJYN_CONFIG=/path/to/domains.txt` overrides the location

`konjyn domains` prints the merged list and the config path it used. In the
menu, option `5 / c` shows a numbered picker: choose an index, type a preset
name like `gmail`, or `c` for a custom domain.

## Layout

```
src/main.rs   CLI parsing and command dispatch
src/menu.rs   interactive menu actions
src/ui.rs     KONJYN wordmark, prompts, boxes, reports
src/ops.rs    split / merge / resep / dedupe / convert / shuffle / stats / preview
src/config.rs email domain presets and the user config file
src/util.rs   line IO, paths, formatting, SplitMix64 RNG
tests/        integration tests for ops and the binary
```

## Test data

`combo/` holds local line lists used while developing. It is intentionally
**excluded from git** (`.gitignore`), together with generated `combo_out/`
folders.

## License

MIT.
