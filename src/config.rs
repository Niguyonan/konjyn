//! KONJYN configuration — a small, purpose-built text format.
//!
//! The shipped defaults live in `konjyn.conf` at the crate root and are
//! embedded with [`include_str!`] only so a missing user config still works.
//! At runtime the first existing file wins:
//!
//! 1. `$KONJYN_CONFIG`
//! 2. `$XDG_CONFIG_HOME/konjyn/config.conf` (or `~/.config/...`, `%APPDATA%`)
//! 3. `./konjyn.conf`
//! 4. `konjyn.conf` next to the executable
//! 5. the embedded defaults
//!
//! Format (v1):
//!
//! ```text
//! konjyn-version = 1
//!
//! [domains]
//! gmail.com
//! domain = hotmail.com
//! # comments start with # or ;
//! ```
//!
//! Changing the file never requires recompiling.

use crate::ops;
use crate::util::Res;
use std::env;
use std::fs;
use std::path::PathBuf;

/// The format this build understands.
pub const CONFIG_VERSION: u32 = 1;

/// Ship-ready defaults, also used when no config file is found.
pub const DEFAULT_CONFIG: &str = include_str!("../konjyn.conf");

#[derive(Debug)]
pub struct DomainConfig {
    pub domains: Vec<String>,
    /// File the domains came from, if any.
    pub path: Option<PathBuf>,
    /// Where `config init` / `domains add` will write when no file is active.
    pub target: Option<PathBuf>,
    pub used_file: bool,
    pub version: u32,
    pub warnings: Vec<String>,
}

#[derive(Debug)]
pub struct ParsedConfig {
    pub domains: Vec<String>,
    pub version: u32,
    pub warnings: Vec<String>,
}

fn override_path() -> Option<PathBuf> {
    match env::var_os("KONJYN_CONFIG") {
        Some(path) if !path.is_empty() => Some(PathBuf::from(path)),
        _ => None,
    }
}

fn user_config_path() -> Option<PathBuf> {
    let base = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .or_else(|| env::var_os("APPDATA").map(PathBuf::from))?;
    Some(base.join("konjyn").join("config.conf"))
}

/// Everything we would read, in priority order.
pub fn candidate_paths() -> Vec<PathBuf> {
    if let Some(path) = override_path() {
        return vec![path];
    }
    let mut paths = Vec::new();
    if let Some(path) = user_config_path() {
        paths.push(path);
    }
    if let Ok(cwd) = env::current_dir() {
        paths.push(cwd.join("konjyn.conf"));
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            paths.push(dir.join("konjyn.conf"));
        }
    }
    paths
}

/// Path that `config init` and `domains add` prefer to create.
pub fn target_path() -> Option<PathBuf> {
    if let Some(path) = override_path() {
        return Some(path);
    }
    if let Some(path) = user_config_path() {
        return Some(path);
    }
    env::current_dir().ok().map(|dir| dir.join("konjyn.conf"))
}

pub fn load() -> DomainConfig {
    let target = target_path();
    let active = candidate_paths().into_iter().find(|path| path.is_file());
    let mut domains = Vec::new();
    let mut warnings = Vec::new();
    let mut version = CONFIG_VERSION;
    let mut used_file = false;

    if let Some(path) = &active {
        match fs::read_to_string(path) {
            Ok(text) => {
                used_file = true;
                let parsed = parse(&text);
                warnings.extend(parsed.warnings);
                domains = parsed.domains;
                version = parsed.version;
            }
            Err(err) => warnings.push(format!("cannot read config {}: {err}", path.display())),
        }
    }

    if domains.is_empty() {
        if used_file {
            warnings.push(
                "config lists no usable domains - falling back to the built-in defaults"
                    .to_string(),
            );
        }
        let parsed = parse(DEFAULT_CONFIG);
        domains = parsed.domains;
        version = parsed.version;
        warnings.extend(parsed.warnings);
        used_file = false;
    }

    DomainConfig {
        domains,
        path: active,
        target,
        used_file,
        version,
        warnings,
    }
}

/// Parse the KONJYN config format.
pub fn parse(text: &str) -> ParsedConfig {
    let mut domains: Vec<String> = Vec::new();
    let mut warnings = Vec::new();
    let mut section = String::new();
    let mut version = CONFIG_VERSION;

    for (index, raw) in text.lines().enumerate() {
        let number = index + 1;
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }

        if line.starts_with('[') {
            if !line.ends_with(']') || line.len() < 3 {
                warnings.push(format!("line {number}: malformed section header"));
                section.clear();
                continue;
            }
            section = line[1..line.len() - 1].trim().to_ascii_lowercase();
            if section.is_empty() {
                warnings.push(format!("line {number}: empty section name"));
            } else if section != "domains" && section != "general" {
                warnings.push(format!("line {number}: unknown section `[{section}]`"));
            }
            continue;
        }

        if let Some((key, value)) = line.split_once('=') {
            let key = key.trim().to_ascii_lowercase();
            let value = value.trim();
            if key == "konjyn-version" || key == "version" {
                match value.parse::<u32>() {
                    Ok(parsed_version) => {
                        version = parsed_version;
                        if parsed_version > CONFIG_VERSION {
                            warnings.push(format!(
                                "line {number}: config version {parsed_version} is newer than supported version {CONFIG_VERSION}"
                            ));
                        }
                    }
                    Err(_) => {
                        warnings.push(format!("line {number}: `{value}` is not a version number"))
                    }
                }
            } else if key == "domain" || key == "domains" {
                if section == "domains" {
                    add_domain(value, number, &mut domains, &mut warnings);
                } else {
                    warnings.push(format!(
                        "line {number}: `{key}` belongs in the [domains] section"
                    ));
                }
            } else {
                warnings.push(format!("line {number}: unknown setting `{key}`"));
            }
            continue;
        }

        match section.as_str() {
            "domains" => add_domain(line, number, &mut domains, &mut warnings),
            "" => warnings.push(format!(
                "line {number}: expected `key = value` or a [section]"
            )),
            _ => warnings.push(format!("line {number}: unexpected entry in `[{section}]`")),
        }
    }

    ParsedConfig {
        domains,
        version,
        warnings,
    }
}

fn strip_comment(line: &str) -> &str {
    match line.find(['#', ';']) {
        Some(index) => &line[..index],
        None => line,
    }
}

fn add_domain(raw: &str, line: usize, domains: &mut Vec<String>, warnings: &mut Vec<String>) {
    let raw = raw.trim();
    if raw.is_empty() {
        return;
    }
    match ops::normalize_domain(raw) {
        Ok(domain) => {
            if !domains
                .iter()
                .any(|known| known.eq_ignore_ascii_case(&domain))
            {
                domains.push(domain);
            }
        }
        Err(err) => warnings.push(format!("line {line}: {err}")),
    }
}

/// Turn `gmail` into the first preset whose label matches, or accept a full
/// domain (with or without a leading `@`).
pub fn resolve(raw: &str, domains: &[String]) -> Res<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("the email domain cannot be empty".to_string());
    }
    if raw.contains('.') || raw.contains('@') {
        return ops::normalize_domain(raw);
    }
    let label = raw.trim_start_matches('@').to_ascii_lowercase();
    for domain in domains {
        let first = domain.split('.').next().unwrap_or("");
        if first.eq_ignore_ascii_case(&label) {
            return Ok(domain.clone());
        }
    }
    Err(format!(
        "unknown email preset `{raw}` - try gmail, hotmail, ... or a full domain"
    ))
}

/// Insert a domain into the `[domains]` section without disturbing the rest.
pub fn append_domain(text: &str, domain: &str) -> String {
    let mut lines: Vec<String> = text.lines().map(|line| line.to_string()).collect();
    let header_index = lines.iter().position(|line| {
        let line = line.trim();
        line.starts_with('[')
            && line.ends_with(']')
            && line[1..line.len() - 1]
                .trim()
                .eq_ignore_ascii_case("domains")
    });

    match header_index {
        Some(header) => {
            let mut insert_at = lines.len();
            for (index, line) in lines.iter().enumerate().skip(header + 1) {
                let trimmed = line.trim_start();
                if trimmed.starts_with('[') && trimmed.ends_with(']') {
                    insert_at = index;
                    break;
                }
            }
            while insert_at > header + 1 && lines[insert_at - 1].trim().is_empty() {
                insert_at -= 1;
            }
            lines.insert(insert_at, domain.to_string());
        }
        None => {
            if !lines.is_empty() && !lines.last().unwrap().trim().is_empty() {
                lines.push(String::new());
            }
            lines.push("[domains]".to_string());
            lines.push(domain.to_string());
        }
    }

    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Append a domain to the active config file (or create it from defaults).
/// Returns `(domain, path, already_known)`.
pub fn add(raw: &str) -> Res<(String, PathBuf, bool)> {
    let domain = ops::normalize_domain(raw)?;
    let existing = candidate_paths().into_iter().find(|path| path.is_file());
    let path = match existing {
        Some(path) => path,
        None => target_path()
            .ok_or_else(|| "cannot locate a config path (set KONJYN_CONFIG)".to_string())?,
    };

    let mut text = if path.is_file() {
        fs::read_to_string(&path)
            .map_err(|e| format!("cannot read config {}: {e}", path.display()))?
    } else {
        DEFAULT_CONFIG.to_string()
    };
    if parse(&text).domains.is_empty() {
        text = DEFAULT_CONFIG.to_string();
    }
    if parse(&text)
        .domains
        .iter()
        .any(|known| known.eq_ignore_ascii_case(&domain))
    {
        return Ok((domain, path, true));
    }

    let updated = append_domain(&text, &domain);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
    }
    fs::write(&path, updated)
        .map_err(|e| format!("cannot write config {}: {e}", path.display()))?;
    Ok((domain, path, false))
}

/// Write the shipped defaults to the preferred config path.
pub fn init(force: bool) -> Res<PathBuf> {
    let path = target_path()
        .ok_or_else(|| "cannot locate a config path (set KONJYN_CONFIG)".to_string())?;
    if path.exists() && !force {
        return Err(format!(
            "config already exists at {} (use --force to overwrite)",
            path.display()
        ));
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
    }
    fs::write(&path, DEFAULT_CONFIG)
        .map_err(|e| format!("cannot write config {}: {e}", path.display()))?;
    Ok(path)
}
