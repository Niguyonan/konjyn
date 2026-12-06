//! The interactive menu — the friendly face of the toolkit.

use crate::config;
use crate::ops::{self, ConvertMode, DedupeMode, DomainSource, SplitMode};
use crate::ui;
use crate::util::{self, Res};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct State {
    last_file: Option<PathBuf>,
    last_dir: Option<PathBuf>,
}

pub fn run() -> Res<()> {
    let mut state = State::default();
    loop {
        ui::screen(state.last_file.as_deref());
        let choice = match ui::prompt("choose", Some("?")) {
            Ok(value) => value,
            Err(err) if err == ui::EOF => {
                ui::goodbye();
                return Ok(());
            }
            Err(err) => return Err(err),
        };

        let acted = match choice.trim().to_ascii_lowercase().as_str() {
            "" | "?" => false,
            "1" | "s" | "split" => {
                action_split(&mut state)?;
                true
            }
            "2" | "m" | "merge" => {
                action_merge(&mut state)?;
                true
            }
            "3" | "r" | "resep" | "sep" => {
                action_resep(&mut state)?;
                true
            }
            "4" | "d" | "dedupe" => {
                action_dedupe(&mut state)?;
                true
            }
            "5" | "c" | "convert" => {
                action_convert(&mut state)?;
                true
            }
            "6" | "h" | "shuffle" => {
                action_shuffle(&mut state)?;
                true
            }
            "7" | "i" | "stats" => {
                action_stats(&mut state)?;
                true
            }
            "8" | "p" | "preview" => {
                action_preview(&mut state)?;
                true
            }
            "0" | "q" | "quit" | "exit" => {
                ui::goodbye();
                return Ok(());
            }
            other => {
                ui::error(&format!("unknown choice `{other}`"));
                true
            }
        };

        if acted {
            ui::pause()?;
        }
    }
}

fn sep_default(input: &Path) -> String {
    let guess = ops::guess_separator(input).unwrap_or_else(|| ":".to_string());
    util::escape_sep(&guess)
}

fn action_split(state: &mut State) -> Res<()> {
    let input = ui::ask_input_file("input list", state.last_file.as_deref())?;
    state.last_file = Some(input.clone());

    let by_parts = ui::ask_bool("split into a fixed number of files", true)?;
    let mode = if by_parts {
        SplitMode::Parts(ui::ask_usize("number of files", Some(2))?)
    } else {
        SplitMode::Lines(ui::ask_usize("lines per file", Some(1000))?)
    };
    let out_dir = ui::prompt_opt("output folder [blank = auto]")?.map(PathBuf::from);

    match ops::split(&input, &mode, out_dir.as_deref()) {
        Ok(outcome) => ui::show_split(&outcome),
        Err(err) => ui::error(&err),
    }
    Ok(())
}

fn action_merge(state: &mut State) -> Res<()> {
    let default_dir = state
        .last_dir
        .clone()
        .or_else(|| {
            state
                .last_file
                .as_ref()
                .and_then(|path| path.parent())
                .map(|path| path.to_path_buf())
        })
        .map(|path| path.display().to_string());
    let raw = ui::ask(
        "files or folder(s) [space separated]",
        default_dir.as_deref(),
    )?;
    let items = util::split_quoted(&raw);
    let inputs = match util::expand_inputs(&items) {
        Ok(inputs) => inputs,
        Err(err) => {
            ui::error(&err);
            return Ok(());
        }
    };
    if let Some(parent) = inputs[0].parent() {
        state.last_dir = Some(parent.to_path_buf());
    }
    ui::success(&format!("{} input file(s)", inputs.len()));

    let dedupe = ui::ask_bool("drop duplicate lines", false)?;
    let mode = if dedupe {
        let by_key = ui::ask_bool("compare only the field before a separator", false)?;
        if by_key {
            let default = sep_default(&inputs[0]);
            DedupeMode::Key(ui::ask_separator("separator", &default)?.into_bytes())
        } else {
            DedupeMode::Line
        }
    } else {
        DedupeMode::Line
    };
    let ignore_case = if dedupe {
        ui::ask_bool("ignore case", false)?
    } else {
        false
    };
    let out = ui::prompt_opt("output file [blank = auto]")?.map(PathBuf::from);

    match ops::merge(&inputs, out.as_deref(), dedupe, ignore_case, &mode) {
        Ok(outcome) => ui::show_merge(&outcome),
        Err(err) => ui::error(&err),
    }
    Ok(())
}

fn action_resep(state: &mut State) -> Res<()> {
    let input = ui::ask_input_file("input list", state.last_file.as_deref())?;
    state.last_file = Some(input.clone());

    let from = ui::ask_separator("current separator", &sep_default(&input))?;
    let remove = ui::ask_bool("remove the separator entirely", false)?;
    let to = if remove {
        String::new()
    } else {
        ui::ask_separator("new separator", "|")?
    };
    let all = ui::ask_bool("replace every occurrence on a line", false)?;
    let out = ui::prompt_opt("output file [blank = auto]")?.map(PathBuf::from);

    match ops::resep(&input, &from, &to, all, out.as_deref()) {
        Ok(outcome) => ui::show_resep(&outcome),
        Err(err) => ui::error(&err),
    }
    Ok(())
}

fn action_dedupe(state: &mut State) -> Res<()> {
    let input = ui::ask_input_file("input list", state.last_file.as_deref())?;
    state.last_file = Some(input.clone());

    let by_key = ui::ask_bool("compare only the field before the separator", false)?;
    let mode = if by_key {
        DedupeMode::Key(ui::ask_separator("separator", &sep_default(&input))?.into_bytes())
    } else {
        DedupeMode::Line
    };
    let ignore_case = ui::ask_bool("ignore case", false)?;
    let out = ui::prompt_opt("output file [blank = auto]")?.map(PathBuf::from);

    match ops::dedupe(&input, out.as_deref(), &mode, ignore_case) {
        Ok(outcome) => ui::show_dedupe(&outcome),
        Err(err) => ui::error(&err),
    }
    Ok(())
}

fn action_convert(state: &mut State) -> Res<()> {
    let input = ui::ask_input_file("input list", state.last_file.as_deref())?;
    state.last_file = Some(input.clone());

    let to_username = ui::ask_bool("turn email:pass into username:pass", true)?;
    let separator = ui::ask_separator("separator", &sep_default(&input))?;
    let domain = if to_username {
        None
    } else {
        let cfg = config::load();
        for warning in &cfg.warnings {
            ui::warn(warning);
        }
        Some(ask_domain(&cfg)?)
    };
    let mode = if to_username {
        ConvertMode::Username
    } else {
        ConvertMode::Email
    };
    let out = ui::prompt_opt("output file [blank = auto]")?.map(PathBuf::from);

    match ops::convert(&input, mode, &separator, domain, out.as_deref()) {
        Ok(outcome) => ui::show_convert(&outcome),
        Err(err) => ui::error(&err),
    }
    Ok(())
}

/// Ask for a seed. A blank entry draws a fresh one and reports it afterwards.
fn ask_seed() -> Res<(u64, bool)> {
    loop {
        match ui::prompt_opt("seed [blank = random]")? {
            None => return Ok((util::Rng::entropy_seed(), false)),
            Some(raw) => match raw.trim().parse::<u64>() {
                Ok(value) => return Ok((value, true)),
                Err(_) => ui::error("seed must be a whole number"),
            },
        }
    }
}

fn ask_domain(cfg: &config::DomainConfig) -> Res<DomainSource> {
    println!();
    println!("  {}", ui::dim("email domains:"));
    let rows = cfg.domains.len().div_ceil(2);
    for row in 0..rows {
        let left = row;
        let right = row + rows;
        let mut line = format!(
            "    {}  {:<26}",
            ui::cyan(&format!("{:>2}", left + 1)),
            cfg.domains[left]
        );
        if right < cfg.domains.len() {
            line.push_str(&format!(
                "{}  {}",
                ui::cyan(&format!("{:>2}", right + 1)),
                cfg.domains[right]
            ));
        }
        println!("{line}");
    }
    println!("    {}  random domain per line", ui::cyan(" r"));
    println!("    {}  custom domain", ui::cyan(" c"));
    if let Some(path) = &cfg.path {
        println!("  {}", ui::dim(&format!("config {}", path.display())));
    } else if let Some(target) = &cfg.target {
        println!(
            "  {}",
            ui::dim(&format!(
                "using built-in defaults ({} not created)",
                target.display()
            ))
        );
    }

    loop {
        let raw = ui::ask("domain", Some("1"))?;
        if raw.eq_ignore_ascii_case("r") || raw.eq_ignore_ascii_case("random") {
            let (seed, seed_was_given) = ask_seed()?;
            return Ok(DomainSource::Random {
                domains: cfg.domains.clone(),
                seed,
                seed_was_given,
            });
        }
        if raw.eq_ignore_ascii_case("c") || raw.eq_ignore_ascii_case("custom") {
            loop {
                let custom = ui::ask("custom domain (e.g. example.com)", None)?;
                match ops::normalize_domain(&custom) {
                    Ok(domain) => return Ok(DomainSource::Fixed(domain)),
                    Err(err) => ui::error(&err),
                }
            }
        }
        if let Ok(index) = raw.parse::<usize>() {
            if (1..=cfg.domains.len()).contains(&index) {
                return Ok(DomainSource::Fixed(cfg.domains[index - 1].clone()));
            }
            ui::error(&format!(
                "pick a number between 1 and {}",
                cfg.domains.len()
            ));
            continue;
        }
        match config::resolve(&raw, &cfg.domains) {
            Ok(domain) => return Ok(DomainSource::Fixed(domain)),
            Err(err) => ui::error(&err),
        }
    }
}

fn action_shuffle(state: &mut State) -> Res<()> {
    let input = ui::ask_input_file("input list", state.last_file.as_deref())?;
    state.last_file = Some(input.clone());

    let seed = loop {
        match ui::prompt_opt("seed [blank = random]")? {
            None => break None,
            Some(raw) => match raw.trim().parse::<u64>() {
                Ok(value) => break Some(value),
                Err(_) => ui::error("seed must be a whole number"),
            },
        }
    };
    let out = ui::prompt_opt("output file [blank = auto]")?.map(PathBuf::from);

    match ops::shuffle(&input, out.as_deref(), seed) {
        Ok(outcome) => ui::show_shuffle(&outcome),
        Err(err) => ui::error(&err),
    }
    Ok(())
}

fn action_stats(state: &mut State) -> Res<()> {
    let input = ui::ask_input_file("input list", state.last_file.as_deref())?;
    state.last_file = Some(input.clone());

    let explicit = ui::ask_bool("use an explicit separator", false)?;
    let separator = if explicit {
        Some(ui::ask_separator("separator", &sep_default(&input))?)
    } else {
        None
    };

    match ops::stats(&input, separator.as_deref()) {
        Ok(stats) => {
            ui::show_stats(&stats);
            if stats.duplicate_lines > 0 {
                ui::info(&format!(
                    "{} duplicate lines found - option 4 can drop them",
                    util::fmt_num(stats.duplicate_lines)
                ));
            }
        }
        Err(err) => ui::error(&err),
    }
    Ok(())
}

fn action_preview(state: &mut State) -> Res<()> {
    let input = ui::ask_input_file("input list", state.last_file.as_deref())?;
    state.last_file = Some(input.clone());

    let count = ui::ask_usize("lines to show", Some(10))?;
    match ops::preview(&input, count) {
        Ok(lines) => ui::show_preview(&input, &lines),
        Err(err) => ui::error(&err),
    }
    Ok(())
}
