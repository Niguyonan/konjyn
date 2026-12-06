use konjyn::ops::{self, DedupeMode, SplitMode};
use konjyn::util;
use std::fs;
use std::path::{Path, PathBuf};

struct Temp {
    path: PathBuf,
}

impl Temp {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!("konjyn-test-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    fn write(&self, name: &str, lines: &[&str]) -> PathBuf {
        let path = self.path.join(name);
        let mut body = String::new();
        for line in lines {
            body.push_str(line);
            body.push('\n');
        }
        fs::write(&path, body).unwrap();
        path
    }

    fn join(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn read_lines(path: &Path) -> Vec<String> {
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|line| line.to_string())
        .collect()
}

#[test]
fn split_into_balanced_parts() {
    let temp = Temp::new("split-parts");
    let lines: Vec<String> = (1..=10).map(|i| format!("user{i}:pass{i}")).collect();
    let refs: Vec<&str> = lines.iter().map(|s| s.as_str()).collect();
    let input = temp.write("list.txt", &refs);

    let outcome = ops::split(&input, &SplitMode::Parts(3), None).unwrap();
    assert_eq!(outcome.total_lines, 10);
    assert_eq!(outcome.per_part, 4);
    assert_eq!(outcome.parts.len(), 3);
    assert!(outcome.out_dir.to_string_lossy().contains("combo_out"));
    assert!(outcome.parts[0]
        .file_name()
        .unwrap()
        .to_string_lossy()
        .contains(".part-01of-03."));

    let counts: Vec<usize> = outcome
        .parts
        .iter()
        .map(|part| read_lines(part).len())
        .collect();
    assert_eq!(counts, vec![4, 4, 2]);
}

#[test]
fn split_by_lines() {
    let temp = Temp::new("split-lines");
    let input = temp.write("list.txt", &["a", "b", "c", "d", "e"]);
    let outcome = ops::split(&input, &SplitMode::Lines(2), None).unwrap();
    let counts: Vec<usize> = outcome
        .parts
        .iter()
        .map(|part| read_lines(part).len())
        .collect();
    assert_eq!(counts, vec![2, 2, 1]);
}

#[test]
fn split_respects_explicit_folder_and_empty_input() {
    let temp = Temp::new("split-folder");
    let input = temp.write("list.txt", &["a", "b", "c", "d"]);
    let out_dir = temp.join("chunks");
    let outcome = ops::split(&input, &SplitMode::Parts(2), Some(&out_dir)).unwrap();
    assert_eq!(outcome.out_dir, out_dir);
    assert_eq!(outcome.parts.len(), 2);
    assert!(outcome.parts.iter().all(|part| part.starts_with(&out_dir)));

    let empty = temp.write("empty.txt", &[]);
    let outcome = ops::split(&empty, &SplitMode::Parts(4), None).unwrap();
    assert!(outcome.parts.is_empty());
}

#[test]
fn merge_joins_and_dedupes() {
    let temp = Temp::new("merge");
    let a = temp.write("a.txt", &["x:1", "y:2"]);
    let b = temp.write("b.txt", &["y:2", "z:3"]);
    let out = temp.join("merged.txt");

    let outcome = ops::merge(
        &[a.clone(), b.clone()],
        Some(&out),
        true,
        false,
        &DedupeMode::Line,
    )
    .unwrap();
    assert_eq!(outcome.lines_in, 4);
    assert_eq!(outcome.written, 3);
    assert_eq!(outcome.removed, 1);
    assert_eq!(read_lines(&out), vec!["x:1", "y:2", "z:3"]);

    let outcome = ops::merge(&[a, b], Some(&out), false, false, &DedupeMode::Line).unwrap();
    assert_eq!(outcome.written, 4);
}

#[test]
fn merge_dedupes_by_key_ignoring_case() {
    let temp = Temp::new("merge-key");
    let a = temp.write("a.txt", &["Alice:one", "bob:two"]);
    let b = temp.write("b.txt", &["alice:three", "carol:four"]);
    let out = temp.join("merged.txt");

    let outcome = ops::merge(
        &[a, b],
        Some(&out),
        true,
        true,
        &DedupeMode::Key(b":".to_vec()),
    )
    .unwrap();
    assert_eq!(outcome.written, 3);
    assert_eq!(read_lines(&out), vec!["Alice:one", "bob:two", "carol:four"]);
}

#[test]
fn dedupe_line_and_key_modes() {
    let temp = Temp::new("dedupe");
    let input = temp.write("list.txt", &["a:1", "a:2", "b:3", "a:1", "no-sep"]);

    let out = temp.join("deduped.txt");
    let outcome = ops::dedupe(&input, Some(&out), &DedupeMode::Line, false).unwrap();
    assert_eq!(outcome.lines, 5);
    assert_eq!(outcome.kept, 4);
    assert_eq!(outcome.removed, 1);

    let out_key = temp.join("deduped-key.txt");
    let outcome = ops::dedupe(
        &input,
        Some(&out_key),
        &DedupeMode::Key(b":".to_vec()),
        false,
    )
    .unwrap();
    assert_eq!(outcome.kept, 3);
    assert_eq!(read_lines(&out_key), vec!["a:1", "b:3", "no-sep"]);
}

#[test]
fn resep_rewrites_first_or_all_occurrences() {
    let temp = Temp::new("resep");
    let input = temp.write("list.txt", &["a:b:c", "plain", ""]);

    let first = temp.join("first.txt");
    let outcome = ops::resep(&input, ":", "|", false, Some(&first)).unwrap();
    assert_eq!(outcome.changed, 1);
    assert_eq!(outcome.untouched, 2);
    assert_eq!(read_lines(&first), vec!["a|b:c", "plain", ""]);

    let all = temp.join("all.txt");
    ops::resep(&input, ":", "|", true, Some(&all)).unwrap();
    assert_eq!(read_lines(&all), vec!["a|b|c", "plain", ""]);

    let stripped = temp.join("stripped.txt");
    ops::resep(&input, ":", "", false, Some(&stripped)).unwrap();
    assert_eq!(read_lines(&stripped), vec!["ab:c", "plain", ""]);
}

#[test]
fn resep_rejects_identical_separators() {
    let temp = Temp::new("resep-same");
    let input = temp.write("list.txt", &["a:b"]);
    assert!(ops::resep(&input, ":", ":", false, None).is_err());
    assert!(ops::resep(&input, "", "|", false, None).is_err());
}

#[test]
fn shuffle_is_reproducible_and_keeps_content() {
    let temp = Temp::new("shuffle");
    let lines: Vec<String> = (1..=200).map(|i| format!("line-{i}")).collect();
    let refs: Vec<&str> = lines.iter().map(|s| s.as_str()).collect();
    let input = temp.write("list.txt", &refs);

    let a = temp.join("a.txt");
    let b = temp.join("b.txt");
    let c = temp.join("c.txt");
    let first = ops::shuffle(&input, Some(&a), Some(42)).unwrap();
    ops::shuffle(&input, Some(&b), Some(42)).unwrap();
    let third = ops::shuffle(&input, Some(&c), Some(7)).unwrap();
    assert_eq!(first.lines, 200);
    assert!(first.seed_was_given);
    assert_eq!(read_lines(&a), read_lines(&b));
    assert_ne!(read_lines(&a), read_lines(&c));
    assert_eq!(third.seed, 7);

    let mut before = read_lines(&input);
    let mut after = read_lines(&a);
    before.sort();
    after.sort();
    assert_eq!(before, after);
}

#[test]
fn stats_counts_lines_keys_and_separators() {
    let temp = Temp::new("stats");
    let input = temp.write("list.txt", &["a:1", "a:2", "", "b:3"]);
    let stats = ops::stats(&input, Some(":")).unwrap();
    assert_eq!(stats.lines, 4);
    assert_eq!(stats.empty, 1);
    assert_eq!(stats.unique, 4);
    assert_eq!(stats.duplicate_lines, 0);
    assert_eq!(stats.unique_keys, 3);
    assert_eq!(stats.duplicate_keys, 1);
    assert_eq!(stats.with_sep, 3);
    assert_eq!(stats.without_sep, 1);
    assert_eq!(stats.min_len, 0);
    assert_eq!(stats.max_len, 3);
    assert_eq!(stats.total_len, 9);
    assert_eq!(stats.bytes, 13);
}

#[test]
fn guess_separator_and_preview() {
    let temp = Temp::new("guess");
    let pipe = temp.write("pipe.txt", &["a|b", "c|d", "e|f", "g|h"]);
    assert_eq!(ops::guess_separator(&pipe).as_deref(), Some("|"));
    let colon = temp.write("colon.txt", &["a:b", "c:d", "e:f"]);
    assert_eq!(ops::guess_separator(&colon).as_deref(), Some(":"));
    let plain = temp.write("plain.txt", &["abc", "def"]);
    assert_eq!(ops::guess_separator(&plain), None);

    let lines = ops::preview(&colon, 2).unwrap();
    assert_eq!(lines, vec!["a:b", "c:d"]);
}

#[test]
fn expand_inputs_sorts_folder_files() {
    let temp = Temp::new("expand");
    let folder = temp.join("lists");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("b.txt"), "2\n").unwrap();
    fs::write(folder.join("a.txt"), "1\n").unwrap();
    fs::write(folder.join("notes.md"), "ignore\n").unwrap();

    let files = util::expand_inputs(&[folder.display().to_string()]).unwrap();
    let names: Vec<String> = files
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, vec!["a.txt", "b.txt"]);
}

#[test]
fn separator_helpers() {
    assert_eq!(util::parse_sep("\\t").unwrap(), "\t");
    assert_eq!(util::parse_sep("\\s").unwrap(), " ");
    assert_eq!(util::parse_sep("::").unwrap(), "::");
    assert!(util::parse_sep("\\n").is_err());
    assert_eq!(util::escape_sep("\t"), "\\t");
    assert_eq!(util::fmt_num(1_234_567), "1,234,567");
    assert_eq!(util::split_quoted("a \"b c\" d"), vec!["a", "b c", "d"]);
}

#[test]
fn crlf_line_endings_are_preserved() {
    let temp = Temp::new("crlf");
    let input = temp.join("win.txt");
    fs::write(&input, "a:1\r\nb:2\r\n").unwrap();

    let out = temp.join("out.txt");
    ops::dedupe(&input, Some(&out), &DedupeMode::Line, false).unwrap();
    assert_eq!(fs::read(&out).unwrap(), b"a:1\r\nb:2\r\n");

    let split = ops::split(&input, &SplitMode::Parts(1), None).unwrap();
    assert_eq!(fs::read(&split.parts[0]).unwrap(), b"a:1\r\nb:2\r\n");
    assert_eq!(util::detect_eol(&input).unwrap(), util::Eol::Crlf);

    let lf = temp.join("unix.txt");
    fs::write(&lf, "a:1\nb:2\n").unwrap();
    assert_eq!(util::detect_eol(&lf).unwrap(), util::Eol::Lf);
}

#[test]
fn convert_email_fields_to_usernames() {
    let temp = Temp::new("convert-user");
    let input = temp.write(
        "list.txt",
        &[
            "Alice@Example.com:pw1",
            "bob:secret",
            "no-sep",
            "",
            "dave@x.org:pw2",
        ],
    );
    let out = temp.join("users.txt");
    let outcome = ops::convert(&input, ops::ConvertMode::Username, ":", None, Some(&out)).unwrap();
    assert_eq!(outcome.lines, 5);
    assert_eq!(outcome.changed, 2);
    assert_eq!(outcome.unchanged, 1);
    assert_eq!(outcome.skipped, 2);
    assert_eq!(outcome.domain, None);
    assert_eq!(
        read_lines(&out),
        vec!["Alice:pw1", "bob:secret", "no-sep", "", "dave:pw2"]
    );
}

#[test]
fn convert_usernames_to_emails_with_domain() {
    let temp = Temp::new("convert-email");
    let input = temp.write(
        "list.txt",
        &["alice:pw", "bob@x.com:pw2", "carol:pa:ss", "no-sep", ""],
    );
    let out = temp.join("mails.txt");
    let outcome = ops::convert(
        &input,
        ops::ConvertMode::Email,
        ":",
        Some("@mail.test"),
        Some(&out),
    )
    .unwrap();
    assert_eq!(outcome.changed, 2);
    assert_eq!(outcome.unchanged, 1);
    assert_eq!(outcome.skipped, 2);
    assert_eq!(outcome.domain.as_deref(), Some("mail.test"));
    assert_eq!(
        read_lines(&out),
        vec![
            "alice@mail.test:pw",
            "bob@x.com:pw2",
            "carol@mail.test:pa:ss",
            "no-sep",
            ""
        ]
    );

    let back = temp.join("back.txt");
    let outcome = ops::convert(&out, ops::ConvertMode::Username, ":", None, Some(&back)).unwrap();
    assert_eq!(outcome.changed, 3);
    assert_eq!(
        read_lines(&back),
        vec!["alice:pw", "bob:pw2", "carol:pa:ss", "no-sep", ""]
    );

    let again = temp.join("again.txt");
    let outcome = ops::convert(&back, ops::ConvertMode::Username, ":", None, Some(&again)).unwrap();
    assert_eq!(outcome.changed, 0);
}

#[test]
fn convert_validates_domains() {
    let temp = Temp::new("convert-domain");
    let input = temp.write("list.txt", &["alice:pw"]);
    assert!(ops::convert(&input, ops::ConvertMode::Email, ":", None, None).is_err());
    assert!(ops::convert(
        &input,
        ops::ConvertMode::Username,
        ":",
        Some("mail.test"),
        None
    )
    .is_err());
    assert!(ops::normalize_domain("a@b").is_err());
    assert!(ops::normalize_domain("bad domain").is_err());
    assert!(ops::normalize_domain("a=b").is_err());
    assert!(ops::normalize_domain("bad/domain").is_err());
    assert_eq!(
        ops::normalize_domain("@Example.COM").unwrap(),
        "Example.COM"
    );
}
