//! The examples of the integrations guide only read: each `dclean` call in its code blocks.

const PAGE: &str = include_str!("../../../apps/docs/src/content/docs/guides/integrations.md");
const READ_ONLY: [&str; 5] = ["scan", "df", "diff", "caches", "clean"];
const FORBIDDEN: [&str; 5] = ["--delete", "--yes", "trash empty", "apps remove", "eval"];

/// The `dclean` calls in the code blocks of `markdown`, each cut at a shell separator.
fn calls(markdown: &str) -> Vec<String> {
    let mut in_code = false;
    let mut found = Vec::new();
    for line in markdown.lines() {
        if line.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if !in_code {
            continue;
        }
        for (i, _) in line.match_indices("dclean") {
            let before = line[..i].chars().last();
            if before.is_some_and(|c| c.is_alphanumeric() || c == '-' || c == '_') {
                continue;
            }
            let call = line[i..].split(['|', ';', ')', '&']).next().unwrap_or("");
            found.push(call.trim().to_owned());
        }
    }
    found
}

/// Why `call` is not a read-only call with `--json` and the path as `"$1"`, or `None`.
fn refusal(call: &str) -> Option<String> {
    if let Some(bad) = FORBIDDEN.iter().find(|f| call.contains(*f)) {
        return Some(format!("`{call}` has `{bad}`"));
    }
    let words: Vec<&str> = call.split_whitespace().collect();
    let sub = words.get(1).copied().unwrap_or("");
    if !READ_ONLY.contains(&sub) {
        return Some(format!("`{call}` is not a read-only subcommand"));
    }
    if sub == "clean" && !words.contains(&"--dry-run") {
        return Some(format!("`{call}` cleans without --dry-run"));
    }
    if !words.contains(&"--json") {
        return Some(format!("`{call}` has no --json"));
    }
    words[2..]
        .iter()
        .find(|w| !w.starts_with("--") && **w != "\"$1\"")
        .map(|w| format!("`{call}` passes `{w}`, not \"$1\""))
}

#[test]
fn integrations_doc_examples_are_read_only() {
    for section in ["## Raycast", "## Alfred", "## Shell"] {
        let start = PAGE.find(section).unwrap_or_else(|| panic!("no {section}"));
        let rest = &PAGE[start + section.len()..];
        let body = &rest[..rest.find("\n## ").unwrap_or(rest.len())];
        assert!(!calls(body).is_empty(), "{section} has no dclean call");
    }
    let all = calls(PAGE);
    for sub in ["scan", "df", "diff", "caches", "clean"] {
        assert!(
            all.iter().any(|c| c.starts_with(&format!("dclean {sub} "))),
            "no example of {sub}"
        );
    }
    for call in &all {
        assert_eq!(refusal(call), None);
    }
}

#[test]
fn integrations_doc_check_refuses_a_cleanup_line() {
    let calls = calls("```sh\nout=$(dclean clean ~/x --yes)\n```\n");
    assert_eq!(calls, ["dclean clean ~/x --yes"]);
    assert!(refusal(&calls[0]).is_some());
    assert!(refusal("dclean clean \"$1\" --json").is_some());
    assert!(refusal("dclean trash empty --json").is_some());
}
