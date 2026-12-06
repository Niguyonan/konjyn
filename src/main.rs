use konjyn::config;
use konjyn::ops::{self, ConvertMode, DedupeMode, DomainSource, SplitMode};
use konjyn::ui;
use konjyn::util::{self, Res};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) if err == ui::EOF => ExitCode::SUCCESS,
        Err(err) => {
            ui::error(&err);
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Res<()> {
    match args.first().map(|arg| arg.as_str()) {
        None => konjyn::menu::run(),
        Some("-h") | Some("--help") | Some("help") => {
            ui::help();
            Ok(())
        }
        Some("-V") | Some("--version") | Some("version") => {
            println!("konjyn {} · made by njyn", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some("menu") => konjyn::menu::run(),
        Some("split") => cmd_split(&args[1..]),
        Some("merge") => cmd_merge(&args[1..]),
        Some("resep") => cmd_resep(&args[1..]),
        Some("dedupe") => cmd_dedupe(&args[1..]),
        Some("user") | Some("username") => cmd_convert(&args[1..], ConvertMode::Username),
        Some("email") => cmd_convert(&args[1..], ConvertMode::Email),
        Some("shuffle") => cmd_shuffle(&args[1..]),
        Some("stats") => cmd_stats(&args[1..]),
        Some("preview") => cmd_preview(&args[1..]),
        Some("domains") => cmd_domains(&args[1..]),
        Some("config") => cmd_config(&args[1..]),
        Some(other) => Err(format!("unknown command `{other}` (try `konjyn --help`)")),
    }
}

#[derive(Default)]
struct Parsed {
    positional: Vec<String>,
    values: Vec<(String, String)>,
    flags: Vec<String>,
}

impl Parsed {
    fn value(&self, names: &[&str]) -> Option<&str> {
        self.values
            .iter()
            .rev()
            .find(|(name, _)| names.contains(&name.as_str()))
            .map(|(_, value)| value.as_str())
    }

    fn flag(&self, names: &[&str]) -> bool {
        self.flags.iter().any(|name| names.contains(&name.as_str()))
    }
}

fn parse(args: &[String], value_opts: &[&str], bool_opts: &[&str]) -> Res<Parsed> {
    let mut parsed = Parsed::default();
    let mut index = 0usize;

    while index < args.len() {
        let arg = &args[index];
        if arg == "--" {
            parsed.positional.extend(args[index + 1..].iter().cloned());
            break;
        }
        if arg.starts_with('-') && arg.len() > 1 {
            let body = arg.trim_start_matches('-');
            let (name, inline) = match body.split_once('=') {
                Some((name, value)) => (name, Some(value.to_string())),
                None => (body, None),
            };
            if value_opts.contains(&name) {
                let value = match inline {
                    Some(value) => value,
                    None => {
                        index += 1;
                        if index >= args.len() {
                            return Err(format!("option `{arg}` needs a value"));
                        }
                        args[index].clone()
                    }
                };
                parsed.values.push((name.to_string(), value));
            } else if bool_opts.contains(&name) {
                if inline.is_some() {
                    return Err(format!("option `{arg}` does not take a value"));
                }
                parsed.flags.push(name.to_string());
            } else {
                return Err(format!("unknown option `{arg}`"));
            }
        } else {
            parsed.positional.push(arg.clone());
        }
        index += 1;
    }
    Ok(parsed)
}

fn input_arg(parsed: &Parsed) -> Res<PathBuf> {
    parsed
        .positional
        .first()
        .map(|raw| util::resolve_input(Path::new(raw)))
        .ok_or_else(|| "missing input file".to_string())
}

fn parse_usize(raw: &str, option: &str) -> Res<usize> {
    match raw.parse::<usize>() {
        Ok(0) => Err(format!("{option} must be greater than zero")),
        Ok(value) => Ok(value),
        Err(_) => Err(format!("{option} expects a whole number, got `{raw}`")),
    }
}

fn dedupe_mode(parsed: &Parsed, input: &Path) -> Res<DedupeMode> {
    match parsed.value(&["by"]).unwrap_or("line") {
        "line" | "lines" | "full" => Ok(DedupeMode::Line),
        "key" | "field" => {
            let separator = match parsed.value(&["sep"]) {
                Some(raw) => util::parse_sep(raw)?,
                None => ops::guess_separator(input).unwrap_or_else(|| ":".to_string()),
            };
            if separator.is_empty() {
                return Err("the separator cannot be empty".to_string());
            }
            Ok(DedupeMode::Key(separator.into_bytes()))
        }
        other => Err(format!("unknown --by value `{other}` (use line or key)")),
    }
}

fn cmd_split(args: &[String]) -> Res<()> {
    let parsed = parse(args, &["parts", "lines", "o", "out"], &["h", "help"])?;
    if parsed.flag(&["h", "help"]) {
        ui::help();
        return Ok(());
    }
    let input = input_arg(&parsed)?;
    let mode = match (parsed.value(&["parts"]), parsed.value(&["lines"])) {
        (Some(_), Some(_)) => return Err("use either --parts or --lines, not both".to_string()),
        (Some(raw), None) => SplitMode::Parts(parse_usize(raw, "--parts")?),
        (None, Some(raw)) => SplitMode::Lines(parse_usize(raw, "--lines")?),
        (None, None) => return Err("missing --parts N or --lines N".to_string()),
    };
    let out = parsed.value(&["o", "out"]).map(PathBuf::from);
    let outcome = ops::split(&input, &mode, out.as_deref())?;
    ui::show_split(&outcome);
    Ok(())
}

fn cmd_merge(args: &[String]) -> Res<()> {
    let parsed = parse(
        args,
        &["o", "out", "by", "sep"],
        &["dedupe", "ignore-case", "h", "help"],
    )?;
    if parsed.flag(&["h", "help"]) {
        ui::help();
        return Ok(());
    }
    let inputs = util::expand_inputs(&parsed.positional)?;
    let dedupe = parsed.flag(&["dedupe"]);
    let ignore_case = parsed.flag(&["ignore-case"]);
    let mode = dedupe_mode(&parsed, &inputs[0])?;
    let out = parsed.value(&["o", "out"]).map(PathBuf::from);
    let outcome = ops::merge(&inputs, out.as_deref(), dedupe, ignore_case, &mode)?;
    ui::show_merge(&outcome);
    Ok(())
}

fn cmd_resep(args: &[String]) -> Res<()> {
    let parsed = parse(args, &["from", "to", "o", "out"], &["all", "h", "help"])?;
    if parsed.flag(&["h", "help"]) {
        ui::help();
        return Ok(());
    }
    let input = input_arg(&parsed)?;
    let from_raw = parsed
        .value(&["from"])
        .ok_or_else(|| "missing --from SEPARATOR".to_string())?;
    let to_raw = parsed
        .value(&["to"])
        .ok_or_else(|| "missing --to SEPARATOR".to_string())?;
    let from = util::parse_sep(from_raw)?;
    let to = util::parse_sep(to_raw)?;
    let all = parsed.flag(&["all"]);
    let out = parsed.value(&["o", "out"]).map(PathBuf::from);
    let outcome = ops::resep(&input, &from, &to, all, out.as_deref())?;
    ui::show_resep(&outcome);
    Ok(())
}

fn cmd_dedupe(args: &[String]) -> Res<()> {
    let parsed = parse(
        args,
        &["o", "out", "by", "sep"],
        &["ignore-case", "h", "help"],
    )?;
    if parsed.flag(&["h", "help"]) {
        ui::help();
        return Ok(());
    }
    let input = input_arg(&parsed)?;
    let mode = dedupe_mode(&parsed, &input)?;
    let ignore_case = parsed.flag(&["ignore-case"]);
    let out = parsed.value(&["o", "out"]).map(PathBuf::from);
    let outcome = ops::dedupe(&input, out.as_deref(), &mode, ignore_case)?;
    ui::show_dedupe(&outcome);
    Ok(())
}

fn cmd_convert(args: &[String], mode: ConvertMode) -> Res<()> {
    let parsed = parse(args, &["sep", "domain", "seed", "o", "out"], &["h", "help"])?;
    if parsed.flag(&["h", "help"]) {
        ui::help();
        return Ok(());
    }
    let input = input_arg(&parsed)?;
    let separator = match parsed.value(&["sep"]) {
        Some(raw) => util::parse_sep(raw)?,
        None => ops::guess_separator(&input).unwrap_or_else(|| ":".to_string()),
    };
    let domain = match mode {
        ConvertMode::Email => {
            let raw_domain = parsed.value(&["domain"]);
            let raw_seed = parsed.value(&["seed"]);
            if raw_domain.is_some() && raw_seed.is_some() {
                return Err("use either --domain or --seed, not both".to_string());
            }
            if raw_domain.is_none() && raw_seed.is_none() {
                return Err("converting to email needs --domain D or --seed N".to_string());
            }
            let cfg = config::load();
            for warning in &cfg.warnings {
                ui::warn(warning);
            }
            Some(match (raw_domain, raw_seed) {
                (Some(raw), None) => DomainSource::Fixed(config::resolve(raw, &cfg.domains)?),
                (None, Some(raw)) => {
                    let seed = raw
                        .parse::<u64>()
                        .map_err(|_| format!("--seed expects a whole number, got `{raw}`"))?;
                    DomainSource::Random {
                        domains: cfg.domains,
                        seed,
                        seed_was_given: true,
                    }
                }
                _ => unreachable!("--domain and --seed combos were checked above"),
            })
        }
        ConvertMode::Username => {
            if parsed.value(&["domain"]).is_some() {
                return Err("--domain only applies to `konjyn email`".to_string());
            }
            if parsed.value(&["seed"]).is_some() {
                return Err("--seed only applies to `konjyn email`".to_string());
            }
            None
        }
    };
    let out = parsed.value(&["o", "out"]).map(PathBuf::from);
    let outcome = ops::convert(&input, mode, &separator, domain, out.as_deref())?;
    ui::show_convert(&outcome);
    Ok(())
}

fn cmd_shuffle(args: &[String]) -> Res<()> {
    let parsed = parse(args, &["seed", "o", "out"], &["h", "help"])?;
    if parsed.flag(&["h", "help"]) {
        ui::help();
        return Ok(());
    }
    let input = input_arg(&parsed)?;
    let seed = match parsed.value(&["seed"]) {
        Some(raw) => Some(
            raw.parse::<u64>()
                .map_err(|_| format!("--seed expects a whole number, got `{raw}`"))?,
        ),
        None => None,
    };
    let out = parsed.value(&["o", "out"]).map(PathBuf::from);
    let outcome = ops::shuffle(&input, out.as_deref(), seed)?;
    ui::show_shuffle(&outcome);
    Ok(())
}

fn cmd_stats(args: &[String]) -> Res<()> {
    let parsed = parse(args, &["sep"], &["h", "help"])?;
    if parsed.flag(&["h", "help"]) {
        ui::help();
        return Ok(());
    }
    let input = input_arg(&parsed)?;
    let separator = match parsed.value(&["sep"]) {
        Some(raw) => Some(util::parse_sep(raw)?),
        None => None,
    };
    let stats = ops::stats(&input, separator.as_deref())?;
    ui::show_stats(&stats);
    Ok(())
}

fn cmd_config(args: &[String]) -> Res<()> {
    let parsed = parse(args, &[], &["force", "h", "help"])?;
    if parsed.flag(&["h", "help"]) {
        ui::help();
        return Ok(());
    }
    match parsed.positional.first().map(|arg| arg.as_str()) {
        None => {
            let cfg = config::load();
            ui::show_config(&cfg);
            Ok(())
        }
        Some("init") => {
            let path = config::init(parsed.flag(&["force"]))?;
            ui::success(&format!("wrote the config to {}", path.display()));
            Ok(())
        }
        Some("path") => {
            let path =
                config::target_path().ok_or_else(|| "cannot locate a config path".to_string())?;
            println!("{}", path.display());
            Ok(())
        }
        Some(other) => Err(format!(
            "unknown config subcommand `{other}` (try `konjyn config`)"
        )),
    }
}

fn cmd_domains(args: &[String]) -> Res<()> {
    let parsed = parse(args, &[], &["h", "help"])?;
    if parsed.flag(&["h", "help"]) {
        ui::help();
        return Ok(());
    }
    match parsed.positional.first().map(|arg| arg.as_str()) {
        None => {
            let cfg = config::load();
            ui::show_domains(&cfg);
            Ok(())
        }
        Some("add") => {
            let raw = parsed.positional.get(1).ok_or_else(|| {
                "missing domain (usage: konjyn domains add example.com)".to_string()
            })?;
            let (domain, path, known) = config::add(raw)?;
            if known {
                ui::info(&format!("{domain} is already available"));
            } else {
                ui::success(&format!("added {domain} to {}", path.display()));
            }
            Ok(())
        }
        Some(other) => Err(format!(
            "unknown domains subcommand `{other}` (try `konjyn domains`)"
        )),
    }
}

fn cmd_preview(args: &[String]) -> Res<()> {
    let parsed = parse(args, &["n"], &["h", "help"])?;
    if parsed.flag(&["h", "help"]) {
        ui::help();
        return Ok(());
    }
    let input = input_arg(&parsed)?;
    let count = match parsed.value(&["n"]) {
        Some(raw) => parse_usize(raw, "--n")?,
        None => 10,
    };
    let lines = ops::preview(&input, count)?;
    ui::show_preview(&input, &lines);
    Ok(())
}
