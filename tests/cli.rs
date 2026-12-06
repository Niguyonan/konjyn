use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_konjyn")
}

fn scratch(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path =
        std::env::temp_dir().join(format!("konjyn-cli-{tag}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn help_and_version_run() {
    let help = Command::new(bin()).arg("--help").output().unwrap();
    assert!(help.status.success());
    let text = String::from_utf8_lossy(&help.stdout);
    assert!(text.contains("USAGE"));
    assert!(text.contains("made by njyn"));

    let version = Command::new(bin()).arg("--version").output().unwrap();
    assert!(version.status.success());
    assert!(String::from_utf8_lossy(&version.stdout)
        .contains(concat!("konjyn ", env!("CARGO_PKG_VERSION"))));
}

#[test]
fn unknown_command_fails_cleanly() {
    let output = Command::new(bin()).arg("nonsense").output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown command"));
}

#[test]
fn cli_split_and_resep_roundtrip() {
    let dir = scratch("roundtrip");
    let input = dir.join("list.txt");
    fs::write(&input, "a:b\nc:d\ne:f\ng:h\n").unwrap();

    let out_dir = dir.join("parts");
    let split = Command::new(bin())
        .args([
            "split",
            input.to_str().unwrap(),
            "--parts",
            "2",
            "-o",
            out_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        split.status.success(),
        "{}",
        String::from_utf8_lossy(&split.stderr)
    );
    assert_eq!(fs::read_dir(&out_dir).unwrap().count(), 2);

    let resep_out = dir.join("rewritten.txt");
    let resep = Command::new(bin())
        .args([
            "resep",
            input.to_str().unwrap(),
            "--from",
            ":",
            "--to=",
            "-o",
            resep_out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        resep.status.success(),
        "{}",
        String::from_utf8_lossy(&resep.stderr)
    );
    assert_eq!(fs::read_to_string(&resep_out).unwrap(), "ab\ncd\nef\ngh\n");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn menu_runs_with_piped_answers() {
    // 7 = stats, answer the prompts, then 0 = quit.
    let dir = scratch("menu");
    let input = dir.join("list.txt");
    fs::write(&input, "a:1\na:2\nb:3\n").unwrap();

    let output = Command::new(bin())
        .arg("menu")
        .env("NO_COLOR", "1")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write;
            let stdin = child.stdin.as_mut().unwrap();
            writeln!(stdin, "7")?;
            writeln!(stdin, "{}", input.display())?;
            writeln!(stdin, "n")?;
            writeln!(stdin)?;
            writeln!(stdin, "0")?;
            child.wait_with_output()
        })
        .unwrap();

    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("operations"));
    assert!(text.contains("stats"));
    assert!(text.contains("duplicates"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cli_converts_users_and_emails() {
    let dir = scratch("convert");
    let input = dir.join("list.txt");
    fs::write(&input, "alice@example.com:pw\nbob:pw2\n").unwrap();

    let users = dir.join("users.txt");
    let result = Command::new(bin())
        .args([
            "user",
            input.to_str().unwrap(),
            "-o",
            users.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(result.status.success());
    assert_eq!(fs::read_to_string(&users).unwrap(), "alice:pw\nbob:pw2\n");

    let mails = dir.join("mails.txt");
    let result = Command::new(bin())
        .args([
            "email",
            input.to_str().unwrap(),
            "--domain",
            "mail.test",
            "-o",
            mails.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(result.status.success());
    assert_eq!(
        fs::read_to_string(&mails).unwrap(),
        "alice@example.com:pw\nbob@mail.test:pw2\n"
    );

    let gmail = dir.join("gmail.txt");
    let result = Command::new(bin())
        .args([
            "email",
            input.to_str().unwrap(),
            "--domain",
            "gmail",
            "-o",
            gmail.to_str().unwrap(),
        ])
        .env("KONJYN_CONFIG", dir.join("no-config.txt"))
        .output()
        .unwrap();
    assert!(result.status.success());
    assert_eq!(
        fs::read_to_string(&gmail).unwrap(),
        "alice@example.com:pw\nbob@gmail.com:pw2\n"
    );

    let missing_domain = Command::new(bin())
        .args(["email", input.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!missing_domain.status.success());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cli_email_seed_picks_from_configured_domains() {
    let dir = scratch("email-seed");
    let input = dir.join("list.txt");
    let body: String = (1..=12).map(|i| format!("user{i}:pw{i}\n")).collect();
    fs::write(&input, body).unwrap();
    let cfg = dir.join("config.conf");
    fs::write(&cfg, "[domains]\na.test\nb.test\n").unwrap();

    let run = |out: &std::path::Path| {
        Command::new(bin())
            .args([
                "email",
                input.to_str().unwrap(),
                "--seed",
                "9",
                "-o",
                out.to_str().unwrap(),
            ])
            .env("KONJYN_CONFIG", &cfg)
            .output()
            .unwrap()
    };

    let first = dir.join("first.txt");
    let result = run(&first);
    assert!(result.status.success());
    let report = String::from_utf8_lossy(&result.stdout);
    assert!(report.contains("random from 2 available"));
    assert!(report.contains("seed"));
    let first_text = fs::read_to_string(&first).unwrap();
    for line in first_text.lines() {
        assert!(
            line.contains("@a.test:") || line.contains("@b.test:"),
            "unexpected domain in {line}"
        );
    }

    let second = dir.join("second.txt");
    assert!(run(&second).status.success());
    assert_eq!(first_text, fs::read_to_string(&second).unwrap());

    let both = Command::new(bin())
        .args([
            "email",
            input.to_str().unwrap(),
            "--seed",
            "1",
            "--domain",
            "gmail.com",
        ])
        .output()
        .unwrap();
    assert!(!both.status.success());
    assert!(String::from_utf8_lossy(&both.stderr).contains("not both"));

    let wrong_mode = Command::new(bin())
        .args(["user", input.to_str().unwrap(), "--seed", "1"])
        .output()
        .unwrap();
    assert!(!wrong_mode.status.success());
    assert!(String::from_utf8_lossy(&wrong_mode.stderr).contains("--seed only applies"));

    let bad_seed = Command::new(bin())
        .args(["email", input.to_str().unwrap(), "--seed", "nope"])
        .output()
        .unwrap();
    assert!(!bad_seed.status.success());
    assert!(String::from_utf8_lossy(&bad_seed.stderr).contains("whole number"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cli_domains_lists_and_adds_custom_entries() {
    let dir = scratch("domains");
    let cfg = dir.join("config.conf");
    fs::write(&cfg, "# mine\n[domains]\ngmail.com\nexample.test\n").unwrap();

    let listed = Command::new(bin())
        .arg("domains")
        .env("KONJYN_CONFIG", &cfg)
        .output()
        .unwrap();
    assert!(listed.status.success());
    let text = String::from_utf8_lossy(&listed.stdout);
    assert!(text.contains("gmail.com"));
    assert!(text.contains("example.test"));
    assert!(text.contains(cfg.to_str().unwrap()));

    let added = Command::new(bin())
        .args(["domains", "add", "corp.example"])
        .env("KONJYN_CONFIG", &cfg)
        .output()
        .unwrap();
    assert!(added.status.success());
    let body = fs::read_to_string(&cfg).unwrap();
    assert!(body.contains("corp.example"));

    let relisted = Command::new(bin())
        .arg("domains")
        .env("KONJYN_CONFIG", &cfg)
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&relisted.stdout).contains("corp.example"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cli_config_init_and_status() {
    let dir = scratch("config-init");
    let cfg = dir.join("nested").join("config.conf");

    let missing = Command::new(bin())
        .arg("domains")
        .env("KONJYN_CONFIG", &cfg)
        .output()
        .unwrap();
    assert!(missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stdout).contains("using built-in defaults"));

    let init = Command::new(bin())
        .args(["config", "init"])
        .env("KONJYN_CONFIG", &cfg)
        .output()
        .unwrap();
    assert!(
        init.status.success(),
        "{}",
        String::from_utf8_lossy(&init.stderr)
    );
    let body = fs::read_to_string(&cfg).unwrap();
    assert!(body.contains("konjyn-version = 1"));
    assert!(body.contains("[domains]"));
    assert!(body.contains("gmail.com"));

    let again = Command::new(bin())
        .args(["config", "init"])
        .env("KONJYN_CONFIG", &cfg)
        .output()
        .unwrap();
    assert!(!again.status.success());

    let forced = Command::new(bin())
        .args(["config", "init", "--force"])
        .env("KONJYN_CONFIG", &cfg)
        .output()
        .unwrap();
    assert!(forced.status.success());

    let shown = Command::new(bin())
        .arg("config")
        .env("KONJYN_CONFIG", &cfg)
        .output()
        .unwrap();
    assert!(shown.status.success());
    let text = String::from_utf8_lossy(&shown.stdout);
    assert!(text.contains("loaded"));
    assert!(text.contains(cfg.to_str().unwrap()));

    let path = Command::new(bin())
        .args(["config", "path"])
        .env("KONJYN_CONFIG", &cfg)
        .output()
        .unwrap();
    assert!(path.status.success());
    assert_eq!(
        String::from_utf8_lossy(&path.stdout).trim(),
        cfg.to_str().unwrap()
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn menu_convert_uses_domain_picker() {
    let dir = scratch("menu-convert");
    let input = dir.join("list.txt");
    fs::write(&input, "alice:pw\n").unwrap();
    let cfg = dir.join("config.conf");
    fs::write(&cfg, "[domains]\ngmail.com\nhotmail.com\n").unwrap();

    let output = Command::new(bin())
        .arg("menu")
        .env("KONJYN_CONFIG", &cfg)
        .env("NO_COLOR", "1")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write;
            let stdin = child.stdin.as_mut().unwrap();
            writeln!(stdin, "5")?;
            writeln!(stdin, "{}", input.display())?;
            writeln!(stdin, "n")?;
            writeln!(stdin)?;
            writeln!(stdin, "1")?;
            writeln!(stdin)?;
            writeln!(stdin)?;
            writeln!(stdin, "0")?;
            child.wait_with_output()
        })
        .unwrap();

    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("email domains"));
    assert!(text.contains("gmail.com"));
    let produced = dir.join("combo_out").join("list.email.txt");
    assert_eq!(
        fs::read_to_string(produced).unwrap(),
        "alice@gmail.com:pw\n"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ascii_mode_uses_plain_glyphs() {
    let out = Command::new(bin())
        .arg("--help")
        .env("KONJYN_ASCII", "1")
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("+---"));
    assert!(text.contains("made by njyn"));
    assert!(!text.contains('█'));
}

fn exe_name() -> &'static str {
    if cfg!(windows) {
        "konjyn.exe"
    } else {
        "konjyn"
    }
}

#[test]
fn bare_name_finds_combo_next_to_the_binary() {
    let dir = scratch("combo-exe");
    let install = dir.join("install");
    fs::create_dir_all(install.join("combo")).unwrap();
    let exe = install.join(exe_name());
    fs::copy(bin(), &exe).unwrap();
    fs::write(
        install.join("combo").join("list.txt"),
        "ada@example.com:pw\n",
    )
    .unwrap();

    let elsewhere = dir.join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    let output = Command::new(&exe)
        .args(["preview", "list.txt"])
        .current_dir(&elsewhere)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("ada@example.com:pw"));
}

#[test]
fn bare_name_finds_combo_in_the_current_directory() {
    let dir = scratch("combo-cwd");
    fs::create_dir_all(dir.join("combo")).unwrap();
    fs::write(dir.join("combo").join("list.txt"), "a:b\nc:d\n").unwrap();

    let output = Command::new(bin())
        .args(["preview", "list.txt"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("a:b"));
}

#[test]
fn a_real_path_wins_over_combo() {
    let dir = scratch("combo-wins");
    fs::create_dir_all(dir.join("combo")).unwrap();
    fs::write(dir.join("combo").join("list.txt"), "combo:line\n").unwrap();
    fs::write(dir.join("list.txt"), "local:line\n").unwrap();

    let output = Command::new(bin())
        .args(["preview", "list.txt"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("local:line"), "{text}");
    assert!(!text.contains("combo:line"), "{text}");
}
