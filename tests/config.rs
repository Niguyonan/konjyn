use konjyn::config;

#[test]
fn parse_reads_sections_settings_and_comments() {
    let text = "\
# konjyn
konjyn-version = 1

[domains]
gmail.com          # inline
@Example.COM
domain = hotmail.com

[general]
future = yes
";
    let parsed = config::parse(text);
    assert_eq!(parsed.version, 1);
    assert_eq!(
        parsed.domains,
        vec!["gmail.com", "Example.COM", "hotmail.com"]
    );
    assert_eq!(parsed.warnings.len(), 1);
    assert!(parsed.warnings[0].contains("unknown setting `future`"));
}

#[test]
fn parse_flags_bad_lines_without_panicking() {
    let text = "gmail.com\n[domains\n[wat]\nthing\n[domains]\nbad domain\nok.test\n";
    let parsed = config::parse(text);
    assert_eq!(parsed.domains, vec!["ok.test"]);
    assert!(parsed
        .warnings
        .iter()
        .any(|w| w.contains("expected `key = value`")));
    assert!(parsed
        .warnings
        .iter()
        .any(|w| w.contains("malformed section")));
    assert!(parsed
        .warnings
        .iter()
        .any(|w| w.contains("unknown section")));
    assert!(parsed
        .warnings
        .iter()
        .any(|w| w.contains("unexpected entry")));
    assert!(parsed
        .warnings
        .iter()
        .any(|w| w.contains("does not look like a domain")));
}

#[test]
fn parse_handles_versions() {
    let parsed = config::parse("konjyn-version = 2\n[domains]\nok.test\n");
    assert_eq!(parsed.version, 2);
    assert!(parsed.warnings.iter().any(|w| w.contains("newer")));

    let broken = config::parse("version = soon\n[domains]\nok.test\n");
    assert!(broken
        .warnings
        .iter()
        .any(|w| w.contains("not a version number")));
}

#[test]
fn shipped_defaults_parse_cleanly() {
    let parsed = config::parse(config::DEFAULT_CONFIG);
    assert!(
        parsed.warnings.is_empty(),
        "default config warnings: {:?}",
        parsed.warnings
    );
    assert!(parsed.domains.len() >= 12);
    for domain in [
        "gmail.com",
        "hotmail.com",
        "outlook.com",
        "yahoo.com",
        "icloud.com",
        "proton.me",
    ] {
        assert!(
            parsed
                .domains
                .iter()
                .any(|known| known.eq_ignore_ascii_case(domain)),
            "{domain} missing from shipped defaults"
        );
    }
}

#[test]
fn append_domain_keeps_later_sections_intact() {
    let base = "konjyn-version = 1\n\n[domains]\na.test\nb.test\n\n[general]\nfuture = yes\n";
    let updated = config::append_domain(base, "c.test");
    assert!(
        updated.contains("a.test\nb.test\nc.test\n\n[general]"),
        "{updated}"
    );
    assert_eq!(
        config::parse(&updated).domains,
        vec!["a.test", "b.test", "c.test"]
    );
}

#[test]
fn append_domain_creates_section_when_missing() {
    let updated = config::append_domain("konjyn-version = 1\n", "x.test");
    assert!(updated.contains("[domains]\nx.test"), "{updated}");
    assert_eq!(config::parse(&updated).domains, vec!["x.test"]);
}

#[test]
fn resolve_expands_presets_and_accepts_full_domains() {
    let domains = vec![
        "gmail.com".to_string(),
        "hotmail.com".to_string(),
        "yahoo.com".to_string(),
    ];
    assert_eq!(config::resolve("gmail", &domains).unwrap(), "gmail.com");
    assert_eq!(config::resolve("GMAIL", &domains).unwrap(), "gmail.com");
    assert_eq!(
        config::resolve("@hotmail.com", &domains).unwrap(),
        "hotmail.com"
    );
    assert_eq!(
        config::resolve("example.org", &domains).unwrap(),
        "example.org"
    );
    assert!(config::resolve("proton", &domains).is_err());
    assert!(config::resolve("", &domains).is_err());
}
