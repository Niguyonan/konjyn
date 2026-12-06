//! Common email domain presets plus a tiny line-based config file.
//!
//! Built-ins live in [`DEFAULT_DOMAINS`]. Users can append their own domains
//! to `$XDG_CONFIG_HOME/konjyn/domains.txt` (or `~/.config/konjyn/domains.txt`,
//! `%APPDATA%\konjyn\domains.txt`). `KONJYN_CONFIG` overrides the file path.
//!
//! The file is deliberately boring: one domain per line, `#` starts a comment,
//! blank lines are ignored. No parser, no surprises.

use crate::ops;
use crate::util::Res;
use std::fs;
use std::io::Write;
use std::path::PathBuf;

pub const DEFAULT_DOMAINS: &[&str] = &[
    "gmail.com",
    "googlemail.com",
    "hotmail.com",
    "outlook.com",
    "live.com",
    "yahoo.com",
    "ymail.com",
    "icloud.com",
    "aol.com",
    "proton.me",
    "protonmail.com",
    "gmx.com",
    "zoho.com",
    "yandex.com",
    "mail.ru",
    "qq.com",
    "163.com",
    "126.com",
];

#[derive(Debug)]
pub struct DomainConfig {
    pub domains: Vec<String>,
    pub path: Option<PathBuf>,
    pub used_file: bool,
    pub warnings: Vec<String>,
}

/// Where the optional user config lives (first hit wins).
pub fn config_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("KONJYN_CONFIG") {
        if !path.is_empty() {
            return Some(PathBuf::from(path));
        }
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))?;
    Some(base.join("konjyn").join("domains.txt"))
}

pub fn load() -> DomainConfig {
    let path = config_path();
    let mut domains: Vec<String> = DEFAULT_DOMAINS.iter().map(|d| d.to_string()).collect();
    let mut used_file = false;
    let mut warnings = Vec::new();

    if let Some(path) = &path {
        if path.is_file() {
            used_file = true;
            match fs::read_to_string(path) {
                Ok(text) => {
                    let (extra, mut issues) = parse_extra(&text);
                    warnings.append(&mut issues);
                    for domain in extra {
                        push_unique(&mut domains, domain);
                    }
                }
                Err(err) => warnings.push(format!("cannot read config {}: {err}", path.display())),
            }
        }
    }

    DomainConfig {
        domains,
        path,
        used_file,
        warnings,
    }
}

/// Parse extra domains from the config file body.
pub fn parse_extra(text: &str) -> (Vec<String>, Vec<String>) {
    let mut domains: Vec<String> = Vec::new();
    let mut warnings = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        match ops::normalize_domain(line) {
            Ok(domain) => push_unique(&mut domains, domain),
            Err(err) => warnings.push(format!("line {}: {err}", index + 1)),
        }
    }
    (domains, warnings)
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

/// Append a domain to the user config. Returns `(domain, path, already_known)`.
pub fn add(raw: &str) -> Res<(String, PathBuf, bool)> {
    let domain = ops::normalize_domain(raw)?;
    let path = config_path()
        .ok_or_else(|| "cannot locate a config folder (set KONJYN_CONFIG)".to_string())?;

    let existing = if path.is_file() {
        let text = fs::read_to_string(&path)
            .map_err(|e| format!("cannot read config {}: {e}", path.display()))?;
        parse_extra(&text).0
    } else {
        Vec::new()
    };

    let is_default = DEFAULT_DOMAINS
        .iter()
        .any(|known| known.eq_ignore_ascii_case(&domain));
    let is_listed = existing
        .iter()
        .any(|known| known.eq_ignore_ascii_case(&domain));
    if is_default || is_listed {
        return Ok((domain, path, true));
    }

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
    }
    let needs_newline = match fs::read_to_string(&path) {
        Ok(text) => !text.is_empty() && !text.ends_with('\n'),
        Err(_) => false,
    };
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| format!("cannot write config {}: {e}", path.display()))?;
    if needs_newline {
        file.write_all(b"\n")
            .map_err(|e| format!("cannot write config {}: {e}", path.display()))?;
    }
    file.write_all(domain.as_bytes())
        .and_then(|_| file.write_all(b"\n"))
        .map_err(|e| format!("cannot write config {}: {e}", path.display()))?;

    Ok((domain, path, false))
}

fn push_unique(domains: &mut Vec<String>, domain: String) {
    if !domains
        .iter()
        .any(|known| known.eq_ignore_ascii_case(&domain))
    {
        domains.push(domain);
    }
}
