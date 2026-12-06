use konjyn::config;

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

#[test]
fn parse_extra_ignores_comments_and_reports_bad_lines() {
    let text = "# comment\n\nexample.test\n@dupe.test\nexample.test\nbad domain\n";
    let (domains, warnings) = config::parse_extra(text);
    assert_eq!(domains, vec!["example.test", "dupe.test"]);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("line 6"));
}

#[test]
fn defaults_cover_the_usual_providers() {
    for domain in [
        "gmail.com",
        "hotmail.com",
        "outlook.com",
        "yahoo.com",
        "icloud.com",
        "proton.me",
    ] {
        assert!(
            config::DEFAULT_DOMAINS.contains(&domain),
            "{domain} missing from presets"
        );
    }
    assert!(config::DEFAULT_DOMAINS.len() >= 12);
}
