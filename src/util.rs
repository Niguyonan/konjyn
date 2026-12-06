//! Small std-only helpers shared by the CLI, the menu and the operations.

use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process;
use std::time::{SystemTime, UNIX_EPOCH};

pub type Res<T> = Result<T, String>;

pub fn err_io(what: &str, path: &Path, e: io::Error) -> String {
    format!("{what} {}: {e}", path.display())
}

fn trim_eol(buf: &mut Vec<u8>) {
    if buf.last() == Some(&b'\n') {
        buf.pop();
    }
    if buf.last() == Some(&b'\r') {
        buf.pop();
    }
}

/// Streaming, allocation-per-line reader for arbitrary (even non-UTF8) lines.
pub struct LineReader {
    path: PathBuf,
    reader: BufReader<File>,
    done: bool,
}

impl LineReader {
    pub fn open(path: &Path) -> Res<Self> {
        let meta = fs::metadata(path).map_err(|e| err_io("cannot open", path, e))?;
        if !meta.is_file() {
            return Err(format!("not a file: {}", path.display()));
        }
        let file = File::open(path).map_err(|e| err_io("cannot open", path, e))?;
        Ok(Self {
            path: path.to_path_buf(),
            reader: BufReader::with_capacity(1 << 20, file),
            done: false,
        })
    }

    /// Next line without its trailing newline / carriage return.
    pub fn next_line(&mut self) -> Res<Option<Vec<u8>>> {
        if self.done {
            return Ok(None);
        }
        let mut buf = Vec::new();
        match self.reader.read_until(b'\n', &mut buf) {
            Ok(0) => {
                self.done = true;
                Ok(None)
            }
            Ok(_) => {
                trim_eol(&mut buf);
                Ok(Some(buf))
            }
            Err(e) => {
                self.done = true;
                Err(err_io("read error in", &self.path, e))
            }
        }
    }
}

impl Iterator for LineReader {
    type Item = Res<Vec<u8>>;

    fn next(&mut self) -> Option<Self::Item> {
        match self.next_line() {
            Ok(Some(line)) => Some(Ok(line)),
            Ok(None) => None,
            Err(e) => Some(Err(e)),
        }
    }
}

pub fn count_lines(path: &Path) -> Res<u64> {
    let mut reader = LineReader::open(path)?;
    let mut count = 0u64;
    while reader.next_line()?.is_some() {
        count += 1;
    }
    Ok(count)
}

pub fn writer_at(path: &Path) -> Res<BufWriter<File>> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| err_io("cannot create", parent, e))?;
        }
    }
    let file = File::create(path).map_err(|e| err_io("cannot write", path, e))?;
    Ok(BufWriter::with_capacity(1 << 20, file))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eol {
    Lf,
    Crlf,
}

impl Eol {
    pub fn as_bytes(self) -> &'static [u8] {
        match self {
            Eol::Lf => b"\n",
            Eol::Crlf => b"\r\n",
        }
    }
}

/// Sniff the first newline to keep the output's line endings familiar.
pub fn detect_eol(path: &Path) -> Res<Eol> {
    let mut file = File::open(path).map_err(|e| err_io("cannot open", path, e))?;
    let mut buf = [0u8; 65536];
    let read = file
        .read(&mut buf)
        .map_err(|e| err_io("read error in", path, e))?;
    let window = &buf[..read];
    match window.iter().position(|&byte| byte == b'\n') {
        Some(pos) if pos > 0 && window[pos - 1] == b'\r' => Ok(Eol::Crlf),
        _ => Ok(Eol::Lf),
    }
}

pub fn write_line(writer: &mut impl Write, line: &[u8], eol: Eol) -> Res<()> {
    writer
        .write_all(line)
        .and_then(|_| writer.write_all(eol.as_bytes()))
        .map_err(|e| format!("write failed: {e}"))
}

pub fn file_stem_str(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "list".to_string())
}

pub fn file_name_str(path: &Path) -> String {
    path.file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "list".to_string())
}

pub fn ext_str(path: &Path) -> Option<String> {
    path.extension().map(|e| e.to_string_lossy().into_owned())
}

pub fn with_ext(name: &str, ext: Option<&str>) -> String {
    match ext {
        Some(e) if !e.is_empty() => format!("{name}.{e}"),
        _ => name.to_string(),
    }
}

/// Folder that receives generated files: `<input dir>/combo_out`.
pub fn out_parent(input: &Path) -> PathBuf {
    match input.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join("combo_out"),
        _ => PathBuf::from("combo_out"),
    }
}

pub fn default_out(input: &Path, tag: &str) -> PathBuf {
    let name = with_ext(
        &format!("{}.{tag}", file_stem_str(input)),
        ext_str(input).as_deref(),
    );
    out_parent(input).join(name)
}

/// Never overwrite: append `-1`, `-2`, ... when the path already exists.
pub fn unique_path(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let parent = path.parent().unwrap_or_else(|| Path::new(""));
    let stem = file_stem_str(path);
    let ext = ext_str(path);
    for n in 1..10_000u32 {
        let candidate = parent.join(with_ext(&format!("{stem}-{n}"), ext.as_deref()));
        if !candidate.exists() {
            return candidate;
        }
    }
    path.to_path_buf()
}

pub fn unique_dir(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let parent = path.parent().unwrap_or_else(|| Path::new(""));
    let name = file_name_str(path);
    for n in 1..10_000u32 {
        let candidate = parent.join(format!("{name}-{n}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    path.to_path_buf()
}

pub fn fmt_num(n: u64) -> String {
    let digits = n.to_string();
    let len = digits.len();
    let mut out = String::with_capacity(len + len / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (len - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

pub fn human_bytes(n: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = n as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{n} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Tiny SplitMix64 generator — deterministic shuffles without a dependency.
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn entropy_seed() -> u64 {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0xA5A5_5A5A_A5A5_5A5A);
        let pid = process::id() as u64;
        let addr = &nanos as *const u64 as usize as u64;
        nanos ^ pid.rotate_left(32) ^ addr.rotate_left(17) ^ 0x9E37_79B9_7F4A_7C15
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform-ish value in `0..n`.
    pub fn below(&mut self, n: usize) -> usize {
        if n <= 1 {
            return 0;
        }
        (self.next_u64() % n as u64) as usize
    }
}

/// Turn `\t` (and friends) typed on the command line into real bytes.
pub fn parse_sep(raw: &str) -> Res<String> {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('t') => out.push('\t'),
                Some('s') => out.push(' '),
                Some('n') | Some('r') => {
                    return Err("a separator cannot contain a newline".to_string())
                }
                Some('0') => return Err("a separator cannot contain NUL".to_string()),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            },
            '\n' | '\r' => return Err("a separator cannot contain a newline".to_string()),
            _ => out.push(c),
        }
    }
    Ok(out)
}

/// Show tabs and the like as escapes in reports and prompts.
pub fn escape_sep(sep: &str) -> String {
    sep.replace('\\', "\\\\")
        .replace('\t', "\\t")
        .replace('\r', "\\r")
        .replace('\n', "\\n")
}

/// Whitespace split that understands "quoted paths with spaces".
pub fn split_quoted(input: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut touched = false;
    for c in input.chars() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                } else {
                    cur.push(c);
                }
            }
            None => {
                if c == '"' || c == '\'' {
                    quote = Some(c);
                    touched = true;
                } else if c.is_whitespace() {
                    if touched || !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                        touched = false;
                    }
                } else {
                    cur.push(c);
                }
            }
        }
    }
    if touched || !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Expand folders (all `.txt` files, sorted) and files into a flat input list.
/// Folder next to the binary that lists can be dropped into.
pub const COMBO_DIR: &str = "combo";

fn exe_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.parent().map(Path::to_path_buf)
}

/// Folders searched for a bare input name, most specific first: `combo/` beside
/// the executable, `combo/` beside the real target of a symlinked executable,
/// then `combo/` in the current directory.
pub fn input_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(dir) = exe_dir() {
        roots.push(dir.join(COMBO_DIR));
        if let Ok(real) = dir.canonicalize() {
            roots.push(real.join(COMBO_DIR));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd.join(COMBO_DIR));
    }
    roots.retain(|path| path.is_dir());
    roots.dedup();
    roots
}

/// Resolve a user supplied input path.
///
/// A path that already exists (absolute, or relative to the current directory)
/// wins untouched. A bare name is then looked up in [`input_roots`], so with a
/// `combo/` folder next to the binary `list.txt` means `combo/list.txt`.
pub fn resolve_input(path: &Path) -> PathBuf {
    if path.is_absolute() || path.exists() {
        return path.to_path_buf();
    }
    for root in input_roots() {
        let candidate = root.join(path);
        if candidate.exists() {
            return candidate;
        }
    }
    path.to_path_buf()
}

pub fn expand_inputs(raw: &[String]) -> Res<Vec<PathBuf>> {
    if raw.is_empty() {
        return Err("no input files".to_string());
    }
    let mut out = Vec::new();
    for item in raw {
        let path = resolve_input(Path::new(item));
        let meta = fs::metadata(&path).map_err(|e| format!("cannot open {item}: {e}"))?;
        if meta.is_dir() {
            let mut files: Vec<PathBuf> = fs::read_dir(&path)
                .map_err(|e| err_io("cannot read folder", &path, e))?
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.path())
                .filter(|p| {
                    p.is_file()
                        && p.extension()
                            .map(|e| e.eq_ignore_ascii_case("txt"))
                            .unwrap_or(false)
                })
                .collect();
            files.sort();
            if files.is_empty() {
                return Err(format!("no .txt files inside {}", path.display()));
            }
            out.extend(files);
        } else if meta.is_file() {
            out.push(path);
        } else {
            return Err(format!("not a file or folder: {}", path.display()));
        }
    }
    if out.is_empty() {
        return Err("no input files".to_string());
    }
    Ok(out)
}
