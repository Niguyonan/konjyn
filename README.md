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

## Screenshots

<img src="screenshots/menu.png" width="760" alt="KONJYN interactive menu">

*The menu — run `konjyn` with no arguments.*

<img src="screenshots/split.png" width="760" alt="KONJYN split report">

*`split` on the demo list — six lines into two balanced three-line parts.*

## Download

Prebuilt binaries live on the
[releases page](https://github.com/Niguyonan/konjyn/releases/latest). Archives are
named `konjyn-<version>-<target>.tar.gz` (`.zip` on Windows) and contain the
binary, `konjyn.conf`, `README.md` and `LICENSE`.

| Platform | Target triple |
| --- | --- |
| macOS 11+ (Apple silicon) | `aarch64-apple-darwin` |
| macOS 10.15+ (Intel) | `x86_64-apple-darwin` |
| Windows 10+ (64-bit) | `x86_64-pc-windows-msvc` |
| Linux (64-bit, glibc) | `x86_64-unknown-linux-gnu` |
| Linux (64-bit, static) | `x86_64-unknown-linux-musl` |
| Linux (arm64) | `aarch64-unknown-linux-gnu` |

```sh
tar -xzf konjyn-0.4.1-aarch64-apple-darwin.tar.gz
cd konjyn-0.4.1-aarch64-apple-darwin
./konjyn
```

Each asset has a `.sha256` next to it and the release carries a combined
`SHA256SUMS` (`sha256sum -c SHA256SUMS`, or `shasum -a 256 -c`). The macOS
builds are not notarized: if Gatekeeper objects, run
`xattr -d com.apple.quarantine ./konjyn` once.

## Build

```sh
cargo build --release
./target/release/konjyn
```

There are no external crates, so the build works offline. For terminals (or
screenshot tools) without the Unicode box glyphs, set `KONJYN_ASCII=1` to get a
plain-ASCII banner and borders. Tests:

```sh
cargo test
```

To cut a local archive for the host, or for any target you have installed:

```sh
scripts/package.sh                        # dist/konjyn-0.4.1-<host>.tar.gz
scripts/package.sh x86_64-apple-darwin    # pick the triple
```

Pushing a `v*` tag builds every target in the table above on GitHub Actions and
publishes them as a release.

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

## Input lookup

A file name is resolved in this order:

1. the path exactly as typed — absolute, or relative to the directory you
   started `konjyn` in;
2. `combo/` next to the `konjyn` binary;
3. `combo/` in the current directory.

Unpack the release into a folder, create `combo/` beside the binary, drop your
lists in, and you only need the file name:

```sh
cd ~/konjyn
./konjyn stats list.txt          # -> ~/konjyn/combo/list.txt
./konjyn preview list.txt -n 5
```

The menu prints the detected `combo` folder under the banner and accepts bare
names at the `input list` prompt too. Nothing changes when the path you type
already exists: that file always wins.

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
konjyn email <file> --seed 7             # random domain per line from the list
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
- `--seed N` — reproducible shuffle, and random-domain email conversion:
  `konjyn email --seed N` spreads the configured domains over the list.
- Separators accept `\t` (tab) and `\s` (space). An empty `--to=""` strips the
  separator.
- `konjyn user` / `konjyn email` only rewrite lines that contain the separator;
  blank fields and lines without one pass through untouched.

Run `konjyn --help` for the full usage text.

## Email domains & config

Presets live in [`konjyn.conf`](konjyn.conf) — a small KONJYN-format file, not
compiled code. Edit it, restart the binary, and the change is live; **no
rebuild required**. The binary embeds a copy so it still works when no file is
found.

```ini
konjyn-version = 1

[domains]
gmail.com
hotmail.com
domain = outlook.com   # `domain = x` also works
# or ; starts a comment
```

Lookup order (first existing file wins):

1. `$KONJYN_CONFIG`
2. `$XDG_CONFIG_HOME/konjyn/config.conf` (or `~/.config/konjyn/config.conf`,
   `%APPDATA%\konjyn\config.conf` on Windows)
3. `./konjyn.conf` (current folder)
4. `konjyn.conf` next to the executable
5. the built-in copy

Manage it from the CLI:

```sh
konjyn config                    # status, active file, init path
konjyn config init               # create the editable config
konjyn config init --force       # reset it to the shipped defaults
konjyn config path               # print the init path
konjyn domains                   # list the domains currently in use
konjyn domains add corp.example  # append to the active config
```

The parser is deliberately forgiving: unknown sections/settings and malformed
domains become warnings (printed by `konjyn config` / `konjyn domains`) instead
of aborting. `email --domain gmail` matches a preset by its first label, and
the menu picker in option `5 / c` lists the same effective domains.

Instead of one fixed domain, `konjyn email --seed N` draws a domain per line
from the same list:

```sh
konjyn email list.txt --seed 7      # alice@hotmail.com, bob@proton.me, ...
```

The draw is keyed on the seed and the username, so it is reproducible and stays
stable when the list is reordered or merged — the same seed gives the same
username the same domain every time. Reproduce a run by reusing its seed (the
report prints it); in the menu picker choose `r` at the domain prompt and leave
the seed blank for a fresh one.

## Layout

```
src/main.rs   CLI parsing and command dispatch
src/menu.rs   interactive menu actions
src/ui.rs     KONJYN wordmark, prompts, boxes, reports
src/ops.rs    split / merge / resep / dedupe / convert / shuffle / stats / preview
src/config.rs config format, lookup order, init/add
src/util.rs   line IO, paths, formatting, SplitMix64 RNG
konjyn.conf   editable default domains + format docs
tests/        integration tests for ops and the binary
scripts/      package.sh, local release archives
.github/      ci (fmt, clippy, tests) and release (tag -> binaries)
```

## Test data

`combo/` holds local line lists used while developing. It is intentionally
**excluded from git** (`.gitignore`), together with generated `combo_out/`
folders.

## License

MIT.
