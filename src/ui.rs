//! Terminal painting: the KONJYN wordmark, menu chrome, prompts and reports.

use crate::config;
use crate::ops;
use crate::util::{self, Res};
use std::env;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Sentinel error meaning "stdin closed" so the menu can exit cleanly.
pub const EOF: &str = "__konjyn_eof__";

const ART: [&str; 6] = [
    "██╗  ██╗  ██████╗  ███╗   ██╗      ██╗ ██╗   ██╗ ███╗   ██╗",
    "██║ ██╔╝ ██╔═══██╗ ████╗  ██║      ██║ ╚██╗ ██╔╝ ████╗  ██║",
    "█████╔╝  ██║   ██║ ██╔██╗ ██║      ██║  ╚████╔╝  ██╔██╗ ██║",
    "██╔═██╗  ██║   ██║ ██║╚██╗██║ ██   ██║   ╚██╔╝   ██║╚██╗██║",
    "██║  ██╗ ╚██████╔╝ ██║ ╚████║ ╚█████╔╝    ██║    ██║ ╚████║",
    "╚═╝  ╚═╝  ╚═════╝  ╚═╝  ╚═══╝  ╚════╝     ╚═╝    ╚═╝  ╚═══╝",
];

const GRADIENT: [u8; 6] = [51, 45, 39, 33, 63, 99];

fn colors_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        io::stdout().is_terminal()
            && env::var_os("NO_COLOR").is_none()
            && env::var("TERM").map(|t| t != "dumb").unwrap_or(true)
    })
}

fn paint(code: &str, text: &str) -> String {
    if colors_on() {
        format!("\x1b[{code}m{text}\x1b[0m")
    } else {
        text.to_string()
    }
}

pub fn cyan(text: &str) -> String {
    paint("96", text)
}
pub fn magenta(text: &str) -> String {
    paint("95", text)
}
pub fn green(text: &str) -> String {
    paint("92", text)
}
pub fn red(text: &str) -> String {
    paint("91", text)
}
pub fn yellow(text: &str) -> String {
    paint("93", text)
}
pub fn dim(text: &str) -> String {
    paint("2", text)
}
pub fn bold(text: &str) -> String {
    paint("1", text)
}

/// Plain-ASCII rendering, for terminals or capture tools without the Unicode
/// box-drawing/block glyphs. Enable with `KONJYN_ASCII=1`.
pub fn ascii_mode() -> bool {
    static ASCII: OnceLock<bool> = OnceLock::new();
    *ASCII.get_or_init(|| match env::var("KONJYN_ASCII") {
        Ok(value) => !value.is_empty() && value != "0",
        Err(_) => false,
    })
}

fn dash() -> &'static str {
    if ascii_mode() {
        "-"
    } else {
        "─"
    }
}
fn bar() -> &'static str {
    if ascii_mode() {
        "|"
    } else {
        "│"
    }
}
fn top_left() -> &'static str {
    if ascii_mode() {
        "+"
    } else {
        "┌"
    }
}
fn top_right() -> &'static str {
    if ascii_mode() {
        "+"
    } else {
        "┐"
    }
}
fn bottom_left() -> &'static str {
    if ascii_mode() {
        "+"
    } else {
        "└"
    }
}
fn bottom_right() -> &'static str {
    if ascii_mode() {
        "+"
    } else {
        "┘"
    }
}
fn round_top_left() -> &'static str {
    if ascii_mode() {
        "+"
    } else {
        "╭"
    }
}
fn round_top_right() -> &'static str {
    if ascii_mode() {
        "+"
    } else {
        "╮"
    }
}
fn round_bottom_left() -> &'static str {
    if ascii_mode() {
        "+"
    } else {
        "╰"
    }
}
fn round_bottom_right() -> &'static str {
    if ascii_mode() {
        "+"
    } else {
        "╯"
    }
}
fn diamond() -> &'static str {
    if ascii_mode() {
        ">"
    } else {
        "◆"
    }
}
fn arrow() -> &'static str {
    if ascii_mode() {
        ">"
    } else {
        "›"
    }
}
fn dot() -> &'static str {
    if ascii_mode() {
        "-"
    } else {
        "·"
    }
}
fn check() -> &'static str {
    if ascii_mode() {
        "+"
    } else {
        "✔"
    }
}
fn cross() -> &'static str {
    if ascii_mode() {
        "x"
    } else {
        "✗"
    }
}

const ART_ASCII: [&str; 5] = [
    r" _  __    ___     _   _        _   __   __   _   _",
    r"| |/ /   / _ \   | \ | |      | |  \ \ / /  | \ | |",
    r"| ' /   | | | |  |  \| |   _  | |   \ V /   |  \| |",
    r"| . \   | |_| |  | . ` |  | |_| |    | |    | . ` |",
    r"|_|\_\   \___/   |_|\_|    \___/     |_|    |_|\_|",
];

pub fn clear() {
    if io::stdout().is_terminal() {
        print!("\x1b[2J\x1b[H");
        let _ = io::stdout().flush();
    }
}

pub fn banner() {
    println!();
    if ascii_mode() {
        for line in ART_ASCII {
            println!("  {}", cyan(line));
        }
    } else {
        for (line, color) in ART.iter().zip(GRADIENT.iter()) {
            println!("  {}", paint(&format!("38;5;{color}"), line));
        }
    }
    let inside = 59usize;
    let left = " combo list toolkit";
    let right = "made by njyn ";
    let pad = inside.saturating_sub(left.chars().count() + right.chars().count());
    println!(
        "  {}",
        dim(&format!(
            "{}{}{}",
            round_top_left(),
            dash().repeat(inside),
            round_top_right()
        ))
    );
    println!(
        "  {}{}{}{}{}",
        dim(bar()),
        dim(left),
        " ".repeat(pad),
        magenta(right),
        dim(bar())
    );
    println!(
        "  {}",
        dim(&format!(
            "{}{}{}",
            round_bottom_left(),
            dash().repeat(inside),
            round_bottom_right()
        ))
    );
}

pub fn screen(last: Option<&Path>) {
    clear();
    banner();
    println!();
    if let Some(root) = util::input_roots().first() {
        println!(
            "  {} {} {}",
            dim("combo"),
            root.display(),
            dim("(type a file name)")
        );
    }
    if let Some(path) = last {
        println!("  {} {}", dim("list"), path.display());
    }
    menu();
}

pub fn menu() {
    let items: [(&str, &str, &str); 9] = [
        ("1", "split", "cut one list into chunks"),
        ("2", "merge", "stack lists into one"),
        ("3", "resep", "rewrite the field separator"),
        ("4", "dedupe", "drop duplicate lines"),
        ("5", "convert", "email <-> username"),
        ("6", "shuffle", "randomize line order"),
        ("7", "stats", "inspect counts and quality"),
        ("8", "preview", "peek at the first lines"),
        ("0", "quit", "leave konjyn"),
    ];
    let widest = items
        .iter()
        .map(|(_, _, desc)| 14 + desc.chars().count())
        .max()
        .unwrap_or(0);
    let top = format!(
        "{}{} operations {}",
        top_left(),
        dash(),
        dash().repeat(widest.saturating_sub(14))
    );
    println!("  {}", magenta(&top));
    for (key, name, desc) in items {
        println!(
            "  {}  {}{}{}",
            magenta(bar()),
            cyan(&format!("{key:<3}")),
            bold(&format!("{name:<9}")),
            dim(desc)
        );
    }
    println!(
        "  {}",
        magenta(&format!(
            "{}{}",
            bottom_left(),
            dash().repeat(widest.saturating_sub(1))
        ))
    );
    println!();
}

fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let suffix = if ascii_mode() { "..." } else { "…" };
    let keep = max.saturating_sub(suffix.chars().count()).max(1);
    let mut out: String = text.chars().take(keep).collect();
    out.push_str(suffix);
    out
}

fn pad_right(text: &str, width: usize) -> String {
    let len = text.chars().count();
    if len >= width {
        text.to_string()
    } else {
        format!("{text}{}", " ".repeat(width - len))
    }
}

fn pct(part: u64, total: u64) -> String {
    if total == 0 {
        "0.0%".to_string()
    } else {
        format!("{:.1}%", part as f64 * 100.0 / total as f64)
    }
}

pub fn report(title: &str, rows: &[(&str, String)]) {
    let label_w = rows
        .iter()
        .map(|(label, _)| label.chars().count())
        .max()
        .unwrap_or(0)
        .max(7);
    let values: Vec<String> = rows.iter().map(|(_, value)| clip(value, 64)).collect();
    let value_w = values
        .iter()
        .map(|value| value.chars().count())
        .max()
        .unwrap_or(0)
        .max(8);
    let inner = label_w + value_w + 4;
    let dashes = inner.saturating_sub(title.chars().count() + 3);

    println!();
    println!(
        "  {}",
        magenta(&format!(
            "{}{} {title} {}{}",
            top_left(),
            dash(),
            dash().repeat(dashes),
            top_right()
        ))
    );
    for ((label, _), value) in rows.iter().zip(values.iter()) {
        println!(
            "  {} {}  {}{} {}",
            magenta(bar()),
            bold(&pad_right(label, label_w)),
            value,
            " ".repeat(value_w - value.chars().count()),
            magenta(bar())
        );
    }
    println!(
        "  {}",
        magenta(&format!(
            "{}{}{}",
            bottom_left(),
            dash().repeat(inner),
            bottom_right()
        ))
    );
    println!();
}

pub fn file_list(title: &str, paths: &[PathBuf]) {
    if paths.is_empty() {
        return;
    }
    println!("  {}", dim(&format!("{title}:")));
    let limit = 10usize;
    let shown = if paths.len() > limit { 6 } else { paths.len() };
    for path in paths.iter().take(shown) {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        println!("    {} {}", dim(dot()), name);
    }
    if paths.len() > limit {
        println!("    {} +{} more", dim(dot()), paths.len() - shown);
    }
}

pub fn info(message: &str) {
    println!("  {} {}", cyan(dot()), message);
}
pub fn success(message: &str) {
    println!("  {} {}", green(check()), message);
}
pub fn warn(message: &str) {
    println!("  {} {}", yellow("!"), message);
}
pub fn error(message: &str) {
    eprintln!("  {} {}", red(cross()), message);
}

pub fn show_split(outcome: &ops::SplitOutcome) {
    let rows = vec![
        ("input", outcome.input.display().to_string()),
        ("lines", util::fmt_num(outcome.total_lines)),
        ("parts", outcome.parts.len().to_string()),
        ("per part", util::fmt_num(outcome.per_part)),
        ("folder", outcome.out_dir.display().to_string()),
    ];
    report("split", &rows);
    file_list("created", &outcome.parts);
    if outcome.total_lines == 0 {
        warn("the input is empty - no parts were written");
    }
}

pub fn show_merge(outcome: &ops::MergeOutcome) {
    let rows = vec![
        ("inputs", outcome.inputs.len().to_string()),
        ("lines in", util::fmt_num(outcome.lines_in)),
        ("written", util::fmt_num(outcome.written)),
        (
            "removed",
            format!(
                "{} ({})",
                util::fmt_num(outcome.removed),
                pct(outcome.removed, outcome.lines_in)
            ),
        ),
        ("output", outcome.out.display().to_string()),
    ];
    report("merge", &rows);
}

pub fn show_resep(outcome: &ops::ResepOutcome) {
    let rows = vec![
        ("input", outcome.input.display().to_string()),
        ("from", util::escape_sep(&outcome.from)),
        ("to", util::escape_sep(&outcome.to)),
        ("lines", util::fmt_num(outcome.lines)),
        (
            "changed",
            format!(
                "{} ({})",
                util::fmt_num(outcome.changed),
                pct(outcome.changed, outcome.lines)
            ),
        ),
        ("untouched", util::fmt_num(outcome.untouched)),
        ("output", outcome.out.display().to_string()),
    ];
    report("resep", &rows);
}

pub fn show_dedupe(outcome: &ops::DedupeOutcome) {
    let rows = vec![
        ("input", outcome.input.display().to_string()),
        ("lines", util::fmt_num(outcome.lines)),
        ("kept", util::fmt_num(outcome.kept)),
        (
            "removed",
            format!(
                "{} ({})",
                util::fmt_num(outcome.removed),
                pct(outcome.removed, outcome.lines)
            ),
        ),
        ("output", outcome.out.display().to_string()),
    ];
    report("dedupe", &rows);
}

pub fn show_convert(outcome: &ops::ConvertOutcome) {
    let mode = match outcome.mode {
        ops::ConvertMode::Username => "email -> username",
        ops::ConvertMode::Email => "username -> email",
    };
    let mut rows = vec![
        ("input", outcome.input.display().to_string()),
        ("mode", mode.to_string()),
        ("separator", util::escape_sep(&outcome.separator)),
    ];
    match &outcome.domain {
        Some(ops::DomainSource::Fixed(domain)) => rows.push(("domain", domain.clone())),
        Some(ops::DomainSource::Random {
            domains,
            seed,
            seed_was_given,
        }) => {
            rows.push(("domain", format!("random from {} available", domains.len())));
            let note = if *seed_was_given { "" } else { " (generated)" };
            rows.push(("seed", format!("{seed}{note}")));
        }
        None => {}
    }
    rows.push(("lines", util::fmt_num(outcome.lines)));
    rows.push(("changed", util::fmt_num(outcome.changed)));
    rows.push(("unchanged", util::fmt_num(outcome.unchanged)));
    rows.push(("skipped", util::fmt_num(outcome.skipped)));
    rows.push(("output", outcome.out.display().to_string()));
    report("convert", &rows);
}

pub fn show_domains(cfg: &config::DomainConfig) {
    println!();
    println!(
        "  {} {}",
        bold("email domains"),
        dim(&format!("({} available)", cfg.domains.len()))
    );
    for (index, domain) in cfg.domains.iter().enumerate() {
        println!("  {}  {}", dim(&format!("{:>2}", index + 1)), domain);
    }
    println!();
    match &cfg.path {
        Some(path) if cfg.used_file => println!("  {} {}", dim("config"), path.display()),
        Some(path) => println!("  {} {} (unreadable)", dim("config"), path.display()),
        None => {
            if let Some(target) = &cfg.target {
                println!("  {} {} (not created)", dim("config"), target.display());
            }
            println!(
                "  {}",
                dim("using built-in defaults - run `konjyn config init` to edit")
            );
        }
    }
    if !cfg.used_file {
        println!(
            "  {}",
            dim("add your own with: konjyn domains add example.com")
        );
    }
    for warning in &cfg.warnings {
        warn(warning);
    }
    println!();
}

pub fn show_config(cfg: &config::DomainConfig) {
    let status = if cfg.used_file {
        "loaded"
    } else {
        "built-in defaults"
    };
    let rows = vec![
        ("status", status.to_string()),
        ("format", format!("v{}", cfg.version)),
        ("domains", cfg.domains.len().to_string()),
    ];
    report("config", &rows);
    match &cfg.path {
        Some(path) => println!("  {} {}", dim("active"), path.display()),
        None => println!("  {} built-in defaults", dim("active")),
    }
    if let Some(target) = &cfg.target {
        println!("  {} {}", dim("init"), target.display());
    }
    if !cfg.used_file {
        println!(
            "  {}",
            dim("create the editable file with: konjyn config init")
        );
    }
    println!(
        "  {}",
        dim("edit the file, restart konjyn - no rebuild needed")
    );
    for warning in &cfg.warnings {
        warn(warning);
    }
    println!();
}

pub fn show_shuffle(outcome: &ops::ShuffleOutcome) {
    let seed = if outcome.seed_was_given {
        util::fmt_num(outcome.seed)
    } else {
        format!("{} (random)", util::fmt_num(outcome.seed))
    };
    let rows = vec![
        ("input", outcome.input.display().to_string()),
        ("lines", util::fmt_num(outcome.lines)),
        ("seed", seed),
        ("output", outcome.out.display().to_string()),
    ];
    report("shuffle", &rows);
}

pub fn show_stats(stats: &ops::Stats) {
    let avg = if stats.lines == 0 {
        0.0
    } else {
        stats.total_len as f64 / stats.lines as f64
    };
    let rows = vec![
        ("file", stats.path.display().to_string()),
        ("size", util::human_bytes(stats.bytes)),
        ("lines", util::fmt_num(stats.lines)),
        ("empty", util::fmt_num(stats.empty)),
        ("unique", util::fmt_num(stats.unique)),
        (
            "duplicates",
            format!(
                "{} ({})",
                util::fmt_num(stats.duplicate_lines),
                pct(stats.duplicate_lines, stats.lines)
            ),
        ),
        ("separator", util::escape_sep(&stats.separator)),
        ("with sep", util::fmt_num(stats.with_sep)),
        ("without", util::fmt_num(stats.without_sep)),
        ("unique keys", util::fmt_num(stats.unique_keys)),
        (
            "dup keys",
            format!(
                "{} ({})",
                util::fmt_num(stats.duplicate_keys),
                pct(stats.duplicate_keys, stats.lines)
            ),
        ),
        (
            "len min/avg/max",
            format!("{} / {:.1} / {}", stats.min_len, avg, stats.max_len),
        ),
    ];
    report("stats", &rows);
}

pub fn show_preview(input: &Path, lines: &[String]) {
    println!();
    println!("  {} {}", dim("preview"), input.display());
    for (index, line) in lines.iter().enumerate() {
        println!(
            "  {} {} {}",
            dim(&format!("{:>4}", index + 1)),
            dim(bar()),
            clip(line, 96)
        );
    }
    if lines.is_empty() {
        warn("the file is empty");
    }
    println!();
}

pub fn prompt(label: &str, default: Option<&str>) -> Res<String> {
    let hint = default
        .map(|value| format!(" {}", dim(&format!("[{value}]"))))
        .unwrap_or_default();
    print!("  {} {}{} {} ", cyan(diamond()), label, hint, cyan(arrow()));
    io::stdout()
        .flush()
        .map_err(|e| format!("cannot write prompt: {e}"))?;
    let mut line = String::new();
    let read = io::stdin()
        .read_line(&mut line)
        .map_err(|e| format!("cannot read input: {e}"))?;
    if read == 0 {
        return Err(EOF.to_string());
    }
    let value = line.trim_end_matches(['\n', '\r']).to_string();
    if value.trim().is_empty() {
        if let Some(fallback) = default {
            return Ok(fallback.to_string());
        }
    }
    Ok(value)
}

/// Text prompt that never returns empty: the default or a retry answers it.
pub fn ask(label: &str, default: Option<&str>) -> Res<String> {
    loop {
        let value = prompt(label, default)?;
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            return Ok(trimmed.to_string());
        }
        warn("a value is required");
    }
}

pub fn prompt_opt(label: &str) -> Res<Option<String>> {
    let value = prompt(label, None)?;
    let trimmed = value.trim();
    if trimmed.is_empty() {
        Ok(None)
    } else {
        Ok(Some(trimmed.to_string()))
    }
}

pub fn ask_input_file(label: &str, default: Option<&Path>) -> Res<PathBuf> {
    let fallback = default.map(|path| path.display().to_string());
    loop {
        let raw = ask(label, fallback.as_deref())?;
        let path = util::resolve_input(Path::new(raw.trim()));
        if path.is_file() {
            return Ok(path);
        }
        let hint = match util::input_roots().first() {
            Some(root) => format!(" (combo: {})", root.display()),
            None => String::new(),
        };
        if path.exists() {
            error(&format!("not a file: {}{hint}", path.display()));
        } else {
            error(&format!("no such file: {}{hint}", path.display()));
        }
    }
}

pub fn ask_usize(label: &str, default: Option<usize>) -> Res<usize> {
    let fallback = default.map(|value| value.to_string());
    loop {
        let raw = ask(label, fallback.as_deref())?;
        match raw.trim().parse::<usize>() {
            Ok(0) => error("enter a number greater than zero"),
            Ok(value) => return Ok(value),
            Err(_) => error("enter a positive whole number"),
        }
    }
}

pub fn ask_bool(label: &str, default: bool) -> Res<bool> {
    loop {
        let hint = if default { "Y/n" } else { "y/N" };
        let raw = prompt(&format!("{label} [{hint}]"), None)?;
        match raw.trim().to_ascii_lowercase().as_str() {
            "" => return Ok(default),
            "y" | "yes" | "1" | "true" => return Ok(true),
            "n" | "no" | "0" | "false" => return Ok(false),
            _ => error("answer y or n"),
        }
    }
}

pub fn ask_separator(label: &str, default_display: &str) -> Res<String> {
    loop {
        let raw = ask(label, Some(default_display))?;
        match util::parse_sep(&raw) {
            Ok(separator) if separator.is_empty() => error("the separator cannot be empty"),
            Ok(separator) => return Ok(separator),
            Err(err) => error(&err),
        }
    }
}

pub fn pause() -> Res<()> {
    println!();
    print!("  {} press enter to continue ", dim(dot()));
    io::stdout()
        .flush()
        .map_err(|e| format!("cannot write prompt: {e}"))?;
    let mut line = String::new();
    let read = io::stdin()
        .read_line(&mut line)
        .map_err(|e| format!("cannot read input: {e}"))?;
    if read == 0 {
        return Err(EOF.to_string());
    }
    Ok(())
}

pub fn goodbye() {
    println!();
    let credit = if ascii_mode() {
        "-- made by njyn"
    } else {
        "— made by njyn"
    };
    println!("  {} session closed {}", dim(dot()), dim(credit));
    println!();
}

pub fn help() {
    banner();
    println!();
    println!("  {}", bold("USAGE"));
    println!("    konjyn                              open the interactive menu");
    println!("    konjyn split <file> --parts N       split into N balanced files");
    println!("    konjyn split <file> --lines N       split every N lines");
    println!("    konjyn merge <path...>              merge files or a folder of .txt");
    println!("          [--dedupe] [--by line|key] [--sep C] [--ignore-case] [-o FILE]");
    println!("    konjyn resep <file> --from C --to C [--all] [-o FILE]");
    println!("    konjyn dedupe <file> [--by line|key] [--sep C] [--ignore-case] [-o FILE]");
    println!("    konjyn user <file> [--sep C] [-o FILE]");
    println!("    konjyn email <file> --domain D [--sep C] [-o FILE]");
    println!("    konjyn email <file> --seed N [--sep C] [-o FILE]");
    println!("    konjyn shuffle <file> [--seed N] [-o FILE]");
    println!("    konjyn stats <file> [--sep C]");
    println!("    konjyn preview <file> [-n N]");
    println!("    konjyn domains                      list the email domains in use");
    println!("    konjyn domains add <domain>         append to the config file");
    println!("    konjyn config                       show config status and paths");
    println!("    konjyn config init [--force]        create the editable config");
    println!();
    println!("  {}", bold("NOTES"));
    println!(
        "    {} separators accept \\t (tab) and \\s (space); `--to \"\"` removes one",
        dot()
    );
    println!(
        "    {} outputs land in combo_out/ next to the input and never overwrite",
        dot()
    );
    println!(
        "    {} a bare file name is also looked up in combo/ beside the binary",
        dot()
    );
    println!(
        "    {} convert rewrites the first field only; other lines pass through",
        dot()
    );
    println!(
        "    {} `--domain gmail` expands a preset; `konjyn domains` lists them",
        dot()
    );
    println!(
        "    {} `--seed N` picks a random domain per line - same seed, same emails",
        dot()
    );
    println!(
        "    {} presets live in konjyn.conf - edit it, no recompile needed",
        dot()
    );
    println!("    {} menu keys also work: s m r d c h i p q", dot());
    println!();
    println!();
}
