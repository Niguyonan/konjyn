//! The list operations: split, merge, resep, dedupe, shuffle, stats, preview.
//!
//! Everything is line oriented and byte safe. Split, merge, resep and dedupe
//! stream line by line; shuffle needs the whole list in memory to reorder it.

use crate::util::{self, LineReader, Res, Rng};
use std::collections::HashSet;
use std::fs;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub enum SplitMode {
    /// Aim for this many (balanced) files.
    Parts(usize),
    /// Exactly this many lines per file.
    Lines(usize),
}

#[derive(Clone, Debug)]
pub enum DedupeMode {
    /// The whole line is the key.
    Line,
    /// Only the field before the first separator is the key.
    Key(Vec<u8>),
}

pub struct SplitOutcome {
    pub input: PathBuf,
    pub total_lines: u64,
    pub per_part: u64,
    pub parts: Vec<PathBuf>,
    pub out_dir: PathBuf,
}

pub struct MergeOutcome {
    pub inputs: Vec<PathBuf>,
    pub lines_in: u64,
    pub written: u64,
    pub removed: u64,
    pub out: PathBuf,
}

pub struct ResepOutcome {
    pub input: PathBuf,
    pub out: PathBuf,
    pub lines: u64,
    pub changed: u64,
    pub untouched: u64,
    pub from: String,
    pub to: String,
}

pub struct DedupeOutcome {
    pub input: PathBuf,
    pub out: PathBuf,
    pub lines: u64,
    pub kept: u64,
    pub removed: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConvertMode {
    /// `user@host:pass` becomes `user:pass`.
    Username,
    /// `user:pass` becomes `user@domain:pass`.
    Email,
}

/// Where the domain for a `username -> email` rewrite comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DomainSource {
    /// One domain for every rewritten line.
    Fixed(String),
    /// A domain per line, chosen from `domains` by a seeded, per-username RNG.
    Random {
        domains: Vec<String>,
        seed: u64,
        /// False when the seed was generated instead of supplied by the user.
        seed_was_given: bool,
    },
}

pub struct ConvertOutcome {
    pub input: PathBuf,
    pub out: PathBuf,
    pub mode: ConvertMode,
    pub separator: String,
    pub domain: Option<DomainSource>,
    pub lines: u64,
    pub changed: u64,
    pub unchanged: u64,
    pub skipped: u64,
}

pub struct ShuffleOutcome {
    pub input: PathBuf,
    pub out: PathBuf,
    pub lines: u64,
    pub seed: u64,
    pub seed_was_given: bool,
}

pub struct Stats {
    pub path: PathBuf,
    pub bytes: u64,
    pub lines: u64,
    pub empty: u64,
    pub unique: u64,
    pub duplicate_lines: u64,
    pub unique_keys: u64,
    pub duplicate_keys: u64,
    pub with_sep: u64,
    pub without_sep: u64,
    pub min_len: usize,
    pub max_len: usize,
    pub total_len: u64,
    pub separator: String,
}

fn find_sub(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    if hay.len() < needle.len() {
        return None;
    }
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Replace the first (or every) occurrence of `needle` with `to`.
fn replace_sub(hay: &[u8], needle: &[u8], to: &[u8], all: bool) -> (Vec<u8>, u64) {
    let mut out = Vec::with_capacity(hay.len());
    let mut i = 0usize;
    let mut count = 0u64;
    while i < hay.len() {
        if (all || count == 0) && hay[i..].starts_with(needle) {
            out.extend_from_slice(to);
            i += needle.len();
            count += 1;
        } else {
            out.push(hay[i]);
            i += 1;
        }
    }
    (out, count)
}

fn dedupe_key(line: &[u8], mode: &DedupeMode) -> Vec<u8> {
    match mode {
        DedupeMode::Line => line.to_vec(),
        DedupeMode::Key(sep) => {
            if sep.is_empty() {
                return line.to_vec();
            }
            match find_sub(line, sep) {
                Some(i) => line[..i].to_vec(),
                None => line.to_vec(),
            }
        }
    }
}

pub fn split(input: &Path, mode: &SplitMode, out_dir: Option<&Path>) -> Res<SplitOutcome> {
    let total = util::count_lines(input)?;
    let per = match *mode {
        SplitMode::Parts(0) => return Err("parts must be greater than zero".to_string()),
        SplitMode::Lines(0) => return Err("lines per part must be greater than zero".to_string()),
        SplitMode::Parts(n) => {
            let n = n as u64;
            if total == 0 {
                0
            } else {
                total.div_ceil(n)
            }
        }
        SplitMode::Lines(k) => k as u64,
    };
    let actual_parts = if total == 0 {
        0
    } else {
        total.div_ceil(per) as usize
    };

    let dir = match out_dir {
        Some(dir) => {
            fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
            dir.to_path_buf()
        }
        None => {
            let wanted =
                util::out_parent(input).join(format!("{}_parts", util::file_stem_str(input)));
            util::unique_dir(&wanted)
        }
    };

    let stem = util::file_stem_str(input);
    let ext = util::ext_str(input);
    let width = actual_parts.to_string().len().max(2);

    let eol = util::detect_eol(input)?;
    let mut reader = LineReader::open(input)?;
    let mut parts: Vec<PathBuf> = Vec::new();
    let mut writer: Option<BufWriter<fs::File>> = None;
    let mut in_part = 0u64;
    let mut idx = 1usize;

    while let Some(line) = reader.next_line()? {
        if writer.is_none() {
            let name = util::with_ext(
                &format!("{stem}.part-{idx:0width$}of-{actual_parts:0width$}"),
                ext.as_deref(),
            );
            let path = dir.join(name);
            writer = Some(util::writer_at(&path)?);
            parts.push(path);
            in_part = 0;
        }
        let w = writer
            .as_mut()
            .ok_or_else(|| "internal error: no open part".to_string())?;
        util::write_line(w, &line, eol)?;
        in_part += 1;
        if in_part >= per {
            if let Some(mut w) = writer.take() {
                w.flush().map_err(|e| format!("flush failed: {e}"))?;
            }
            idx += 1;
        }
    }
    if let Some(mut w) = writer.take() {
        w.flush().map_err(|e| format!("flush failed: {e}"))?;
    }

    Ok(SplitOutcome {
        input: input.to_path_buf(),
        total_lines: total,
        per_part: per,
        parts,
        out_dir: dir,
    })
}

pub fn merge(
    inputs: &[PathBuf],
    out: Option<&Path>,
    dedupe: bool,
    ignore_case: bool,
    mode: &DedupeMode,
) -> Res<MergeOutcome> {
    if inputs.is_empty() {
        return Err("no input files".to_string());
    }
    let out_path = match out {
        Some(path) => path.to_path_buf(),
        None => {
            let wanted = util::out_parent(&inputs[0]).join("merged.txt");
            util::unique_path(&wanted)
        }
    };

    let eol = util::detect_eol(&inputs[0])?;
    let mut writer = util::writer_at(&out_path)?;
    let mut seen: HashSet<Vec<u8>> = HashSet::new();
    let mut lines_in = 0u64;
    let mut written = 0u64;

    for path in inputs {
        let mut reader = LineReader::open(path)?;
        while let Some(line) = reader.next_line()? {
            lines_in += 1;
            if dedupe {
                let mut key = dedupe_key(&line, mode);
                if ignore_case {
                    key.make_ascii_lowercase();
                }
                if !seen.insert(key) {
                    continue;
                }
            }
            util::write_line(&mut writer, &line, eol)?;
            written += 1;
        }
    }
    writer.flush().map_err(|e| format!("flush failed: {e}"))?;

    Ok(MergeOutcome {
        inputs: inputs.to_vec(),
        lines_in,
        written,
        removed: lines_in - written,
        out: out_path,
    })
}

pub fn resep(
    input: &Path,
    from: &str,
    to: &str,
    all: bool,
    out: Option<&Path>,
) -> Res<ResepOutcome> {
    if from.is_empty() {
        return Err("the current separator cannot be empty".to_string());
    }
    if from == to {
        return Err("the current and new separators are identical".to_string());
    }
    for (label, sep) in [("current", from), ("new", to)] {
        if sep.contains('\n') || sep.contains('\r') {
            return Err(format!("the {label} separator cannot contain a newline"));
        }
    }

    let out_path = match out {
        Some(path) => path.to_path_buf(),
        None => util::unique_path(&util::default_out(input, "resep")),
    };

    let from_b = from.as_bytes();
    let to_b = to.as_bytes();
    let eol = util::detect_eol(input)?;
    let mut reader = LineReader::open(input)?;
    let mut writer = util::writer_at(&out_path)?;
    let mut lines = 0u64;
    let mut changed = 0u64;
    let mut untouched = 0u64;

    while let Some(line) = reader.next_line()? {
        lines += 1;
        let (rewritten, hits) = replace_sub(&line, from_b, to_b, all);
        if hits > 0 {
            changed += 1;
        } else {
            untouched += 1;
        }
        util::write_line(&mut writer, &rewritten, eol)?;
    }
    writer.flush().map_err(|e| format!("flush failed: {e}"))?;

    Ok(ResepOutcome {
        input: input.to_path_buf(),
        out: out_path,
        lines,
        changed,
        untouched,
        from: from.to_string(),
        to: to.to_string(),
    })
}

pub fn dedupe(
    input: &Path,
    out: Option<&Path>,
    mode: &DedupeMode,
    ignore_case: bool,
) -> Res<DedupeOutcome> {
    let out_path = match out {
        Some(path) => path.to_path_buf(),
        None => util::unique_path(&util::default_out(input, "deduped")),
    };

    let eol = util::detect_eol(input)?;
    let mut reader = LineReader::open(input)?;
    let mut writer = util::writer_at(&out_path)?;
    let mut seen: HashSet<Vec<u8>> = HashSet::new();
    let mut lines = 0u64;
    let mut kept = 0u64;

    while let Some(line) = reader.next_line()? {
        lines += 1;
        let mut key = dedupe_key(&line, mode);
        if ignore_case {
            key.make_ascii_lowercase();
        }
        if seen.insert(key) {
            util::write_line(&mut writer, &line, eol)?;
            kept += 1;
        }
    }
    writer.flush().map_err(|e| format!("flush failed: {e}"))?;

    Ok(DedupeOutcome {
        input: input.to_path_buf(),
        out: out_path,
        lines,
        kept,
        removed: lines - kept,
    })
}

/// Validate the domain used when appending an address: accept `example.com`
/// or `@example.com`, reject spaces, extra `@` and separators.
pub fn normalize_domain(raw: &str) -> Res<String> {
    let domain = raw.trim().trim_start_matches('@');
    if domain.is_empty() {
        return Err("the email domain cannot be empty".to_string());
    }
    if !domain
        .chars()
        .all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        return Err(format!(
            "`{domain}` does not look like a domain (try example.com)"
        ));
    }
    Ok(domain.to_string())
}

/// Stable per-username draw: the same seed and first field always land on the
/// same domain, whatever order the list is in. FNV-1a spreads the bytes, then a
/// SplitMix64 step spreads the result over the pool.
fn seeded_domain_index(seed: u64, field: &[u8], len: usize) -> usize {
    let mut hash = 0xcbf2_9ce4_8422_2325u64 ^ seed;
    for &byte in field {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    Rng::new(hash ^ seed.rotate_left(32)).below(len)
}

pub fn convert(
    input: &Path,
    mode: ConvertMode,
    separator: &str,
    domain: Option<DomainSource>,
    out: Option<&Path>,
) -> Res<ConvertOutcome> {
    if separator.is_empty() {
        return Err("the separator cannot be empty".to_string());
    }
    let domain = match mode {
        ConvertMode::Username => {
            if domain.is_some() {
                return Err("a domain only applies when converting to email".to_string());
            }
            None
        }
        ConvertMode::Email => {
            let source = domain
                .ok_or_else(|| "converting to email needs a domain or a domain list".to_string())?;
            Some(match source {
                DomainSource::Fixed(raw) => DomainSource::Fixed(normalize_domain(&raw)?),
                DomainSource::Random {
                    domains,
                    seed,
                    seed_was_given,
                } => {
                    if domains.is_empty() {
                        return Err("the email domain list is empty".to_string());
                    }
                    let mut pool: Vec<String> = Vec::with_capacity(domains.len());
                    for raw in &domains {
                        let domain = normalize_domain(raw)?;
                        if !pool.iter().any(|known| known.eq_ignore_ascii_case(&domain)) {
                            pool.push(domain);
                        }
                    }
                    DomainSource::Random {
                        domains: pool,
                        seed,
                        seed_was_given,
                    }
                }
            })
        }
    };

    let sep_b = separator.as_bytes();
    let tag = match mode {
        ConvertMode::Username => "username",
        ConvertMode::Email => "email",
    };
    let out_path = match out {
        Some(path) => path.to_path_buf(),
        None => util::unique_path(&util::default_out(input, tag)),
    };
    let eol = util::detect_eol(input)?;
    let mut reader = LineReader::open(input)?;
    let mut writer = util::writer_at(&out_path)?;
    let mut lines = 0u64;
    let mut changed = 0u64;
    let mut unchanged = 0u64;
    let mut skipped = 0u64;

    while let Some(line) = reader.next_line()? {
        lines += 1;
        let Some(pos) = find_sub(&line, sep_b) else {
            skipped += 1;
            util::write_line(&mut writer, &line, eol)?;
            continue;
        };
        let field = &line[..pos];
        let rest = &line[pos..];
        if field.is_empty() {
            skipped += 1;
            util::write_line(&mut writer, &line, eol)?;
            continue;
        }

        let rewritten: Option<Vec<u8>> = match mode {
            ConvertMode::Username => match field.iter().rposition(|&byte| byte == b'@') {
                Some(at) if at > 0 => {
                    let mut buf = Vec::with_capacity(at + rest.len());
                    buf.extend_from_slice(&field[..at]);
                    buf.extend_from_slice(rest);
                    Some(buf)
                }
                _ => None,
            },
            ConvertMode::Email => {
                if field.contains(&b'@') {
                    None
                } else {
                    let domain_bytes: &[u8] = match domain.as_ref() {
                        Some(DomainSource::Fixed(value)) => value.as_bytes(),
                        Some(DomainSource::Random { domains, seed, .. }) => {
                            let index = seeded_domain_index(*seed, field, domains.len());
                            domains[index].as_bytes()
                        }
                        None => {
                            return Err(
                                "internal error: email conversion without a domain".to_string()
                            )
                        }
                    };
                    let mut buf =
                        Vec::with_capacity(field.len() + 1 + domain_bytes.len() + rest.len());
                    buf.extend_from_slice(field);
                    buf.push(b'@');
                    buf.extend_from_slice(domain_bytes);
                    buf.extend_from_slice(rest);
                    Some(buf)
                }
            }
        };

        match rewritten {
            Some(buf) => {
                changed += 1;
                util::write_line(&mut writer, &buf, eol)?;
            }
            None => {
                unchanged += 1;
                util::write_line(&mut writer, &line, eol)?;
            }
        }
    }
    writer.flush().map_err(|e| format!("flush failed: {e}"))?;

    Ok(ConvertOutcome {
        input: input.to_path_buf(),
        out: out_path,
        mode,
        separator: separator.to_string(),
        domain,
        lines,
        changed,
        unchanged,
        skipped,
    })
}

pub fn shuffle(input: &Path, out: Option<&Path>, seed: Option<u64>) -> Res<ShuffleOutcome> {
    let out_path = match out {
        Some(path) => path.to_path_buf(),
        None => util::unique_path(&util::default_out(input, "shuffled")),
    };

    let mut reader = LineReader::open(input)?;
    let mut lines: Vec<Vec<u8>> = Vec::new();
    while let Some(line) = reader.next_line()? {
        lines.push(line);
    }

    let eol = util::detect_eol(input)?;
    let seed_was_given = seed.is_some();
    let seed_used = seed.unwrap_or_else(Rng::entropy_seed);
    let mut rng = Rng::new(seed_used);
    for i in (1..lines.len()).rev() {
        let j = rng.below(i + 1);
        lines.swap(i, j);
    }

    let mut writer = util::writer_at(&out_path)?;
    for line in &lines {
        util::write_line(&mut writer, line, eol)?;
    }
    writer.flush().map_err(|e| format!("flush failed: {e}"))?;

    Ok(ShuffleOutcome {
        input: input.to_path_buf(),
        out: out_path,
        lines: lines.len() as u64,
        seed: seed_used,
        seed_was_given,
    })
}

pub fn stats(input: &Path, separator: Option<&str>) -> Res<Stats> {
    let sep = match separator {
        Some(s) => s.to_string(),
        None => guess_separator(input).unwrap_or_else(|| ":".to_string()),
    };
    if sep.is_empty() {
        return Err("the separator cannot be empty".to_string());
    }
    let sep_b = sep.as_bytes();
    let bytes = fs::metadata(input)
        .map_err(|e| util::err_io("cannot inspect", input, e))?
        .len();

    let mut reader = LineReader::open(input)?;
    let mut lines = 0u64;
    let mut empty = 0u64;
    let mut with_sep = 0u64;
    let mut total_len = 0u64;
    let mut min_len = usize::MAX;
    let mut max_len = 0usize;
    let mut unique_lines: HashSet<Vec<u8>> = HashSet::new();
    let mut unique_keys: HashSet<Vec<u8>> = HashSet::new();
    let key_mode = DedupeMode::Key(sep_b.to_vec());

    while let Some(line) = reader.next_line()? {
        lines += 1;
        let len = line.len();
        if len == 0 {
            empty += 1;
        }
        total_len += len as u64;
        min_len = min_len.min(len);
        max_len = max_len.max(len);
        if find_sub(&line, sep_b).is_some() {
            with_sep += 1;
        }
        unique_keys.insert(dedupe_key(&line, &key_mode));
        unique_lines.insert(line);
    }

    let unique = unique_lines.len() as u64;
    let unique_keys = unique_keys.len() as u64;
    Ok(Stats {
        path: input.to_path_buf(),
        bytes,
        lines,
        empty,
        unique,
        duplicate_lines: lines - unique,
        unique_keys,
        duplicate_keys: lines - unique_keys,
        with_sep,
        without_sep: lines - with_sep,
        min_len: if lines == 0 { 0 } else { min_len },
        max_len,
        total_len,
        separator: sep,
    })
}

/// Best-effort separator sniffing over the first 2048 non-empty lines.
pub fn guess_separator(input: &Path) -> Option<String> {
    let mut reader = LineReader::open(input).ok()?;
    let mut sample: Vec<Vec<u8>> = Vec::new();
    while sample.len() < 2048 {
        match reader.next_line() {
            Ok(Some(line)) => {
                if !line.is_empty() {
                    sample.push(line);
                }
            }
            _ => break,
        }
    }
    if sample.is_empty() {
        return None;
    }

    let candidates = [":", "|", ";", ",", "\t", " "];
    let mut best: Option<(usize, &str)> = None;
    for candidate in candidates {
        let needle = candidate.as_bytes();
        let hits = sample
            .iter()
            .filter(|line| find_sub(line, needle).is_some())
            .count();
        if hits * 2 < sample.len() {
            continue;
        }
        if best.map(|(score, _)| hits > score).unwrap_or(true) {
            best = Some((hits, candidate));
        }
    }
    best.map(|(_, sep)| sep.to_string())
}

pub fn preview(input: &Path, n: usize) -> Res<Vec<String>> {
    let mut reader = LineReader::open(input)?;
    let mut out = Vec::new();
    while out.len() < n {
        match reader.next_line()? {
            Some(line) => out.push(String::from_utf8_lossy(&line).into_owned()),
            None => break,
        }
    }
    Ok(out)
}
