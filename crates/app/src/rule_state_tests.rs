//! The rules that ship verified: they take part in an ordinary scan, a user disable, an
//! override, and an approval still win, and a report-only match is never cleaned.

use std::fs;

use dclean_core::{Rule, all_rules, proposed_file, rule_toml};

use crate::rules::tests::{fixture, zig};
use crate::{App, RuleState, RuleView};

fn view(app: &App, id: &str) -> Option<RuleView> {
    app.list_rules().unwrap().into_iter().find(|r| r.id == id)
}

/// Writes `toml` as the rule file `name` of `rules.d` of the app in `dir`.
fn rule_file(dir: &std::path::Path, name: &str, toml: &str) {
    fs::create_dir_all(dir.join("config/rules.d")).unwrap();
    fs::write(dir.join("config/rules.d").join(name), toml).unwrap();
}

fn state_of(app: &App, id: &str) -> (RuleState, String) {
    let v = view(app, id).unwrap();
    (v.state, v.state_reason)
}

#[test]
fn rules_verified_project_rule_matches_in_an_ordinary_scan_without_its_command() {
    let (dir, app) = fixture("verified-match");
    // Carthage shipped off before its check; it is on now and matches next to a Cartfile.
    fs::create_dir_all(dir.join("projects/ios/Carthage/Build")).unwrap();
    fs::write(dir.join("projects/ios/Cartfile"), "").unwrap();
    fs::write(dir.join("projects/ios/Carthage/Build/lib"), vec![1u8; 4096]).unwrap();
    // A rule with a clean command: the scan must never run it.
    fs::create_dir_all(dir.join("projects/probe/probe-out")).unwrap();
    fs::write(dir.join("projects/probe/probe.mark"), "").unwrap();
    let ran = dir.join("ran");
    rule_file(
        &dir,
        "probe.toml",
        &format!(
            "[[rule]]\nid = \"probe\"\nname = \"Probe\"\nsafety = \"safe\"\n\
             markers = [\"probe.mark\"]\ndirs = [\"probe-out\"]\n\
             clean_cmd = \"touch {}\"\ncommand_only = true\n",
            ran.display()
        ),
    );
    let carthage = view(&app, "carthage").unwrap();
    assert!(carthage.enabled, "a verified rule is on by default");
    assert!(carthage.disposition.and_then(|d| d.source).is_some());

    app.scan(Some(dir.join("projects").display().to_string()))
        .unwrap();
    app.list_caches().unwrap();
    let found = app.list_candidates().unwrap();
    assert!(
        found
            .iter()
            .any(|c| c.rule_id == "carthage" && c.path.ends_with("ios/Carthage"))
    );
    assert!(found.iter().any(|c| c.rule_id == "probe"));
    assert_eq!(state_of(&app, "carthage").0, RuleState::Found);
    assert!(!ran.exists(), "discovery ran a clean command");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rules_verified_absent_tool_is_evaluated_with_no_match() {
    let (dir, app) = fixture("verified-absent");
    // The tool is not installed: its cache path does not exist.
    rule_file(
        &dir,
        "torch.toml",
        &format!(
            "[[rule]]\nid = \"torch-hub\"\nname = \"PyTorch hub cache\"\n\
             ecosystem = \"ai\"\nsafety = \"caution\"\npaths = [\"{}\"]\n\
             restore = \"download again\"\n",
            dir.join("no-torch/.cache/torch").display()
        ),
    );
    let caches = app.list_caches().unwrap();
    assert!(!caches.iter().any(|c| c.rule_id == "torch-hub"));
    assert_eq!(
        state_of(&app, "torch-hub"),
        (
            RuleState::NoMatch,
            "the last cache measure found no match".to_owned()
        )
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rules_verified_user_disable_override_and_approval_still_win() {
    let (dir, app) = fixture("verified-disable");
    fs::create_dir_all(dir.join("projects/ios/Carthage")).unwrap();
    fs::write(dir.join("projects/ios/Cartfile"), "").unwrap();
    fs::write(dir.join("projects/ios/Carthage/lib"), vec![1u8; 4096]).unwrap();
    fs::create_dir_all(dir.join("projects/clj/.cpcache")).unwrap();
    fs::write(dir.join("projects/clj/deps.edn"), "{}").unwrap();
    fs::write(dir.join("projects/clj/.cpcache/cp"), vec![1u8; 4096]).unwrap();
    // A rules.d override switches off the verified rule "clojure".
    let clojure = all_rules(&dir.join("no-rules.d"), &Default::default())
        .unwrap()
        .into_iter()
        .find(|r| r.id == "clojure")
        .unwrap();
    rule_file(
        &dir,
        "clojure.toml",
        &rule_toml(&Rule {
            enabled: false,
            disposition: None,
            ..clojure
        })
        .unwrap(),
    );
    // A proposed rule waits for approval.
    rule_file(
        &dir,
        &proposed_file("myzig"),
        &rule_toml(&Rule {
            enabled: false,
            ..zig()
        })
        .unwrap(),
    );
    // The user switches off the verified rule "carthage".
    app.set_rule_enabled("carthage", false).unwrap();

    app.scan(Some(dir.join("projects").display().to_string()))
        .unwrap();
    let found = app.list_candidates().unwrap();
    for id in ["carthage", "clojure", "myzig"] {
        assert!(!found.iter().any(|c| c.rule_id == id), "{id} matched");
    }
    assert_eq!(
        state_of(&app, "carthage"),
        (RuleState::Off, "you switched it off".to_owned())
    );
    assert_eq!(
        state_of(&app, "clojure"),
        (RuleState::Off, "its rule file switches it off".to_owned())
    );
    assert_eq!(state_of(&app, "myzig").0, RuleState::Off);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rules_report_only_match_shows_its_size_but_stays_out_of_cleanable_totals() {
    let (dir, app) = fixture("report-only");
    fs::create_dir_all(dir.join("VirtualBox VMs/win")).unwrap();
    let vms = dunce::canonicalize(dir.join("VirtualBox VMs")).unwrap();
    fs::write(vms.join("win/disk.vdi"), vec![1u8; 64 << 10]).unwrap();
    let mut vbox = all_rules(&dir.join("no-rules.d"), &Default::default())
        .unwrap()
        .into_iter()
        .find(|r| r.id == "virtualbox-vms")
        .unwrap();
    assert!(vbox.enabled && vbox.reports_only());
    vbox.paths = vec![vms.display().to_string()];
    rule_file(&dir, "vbox.toml", &rule_toml(&vbox).unwrap());
    // A project rule that only reports.
    fs::create_dir_all(dir.join("projects/probe/probe-out")).unwrap();
    fs::write(dir.join("projects/probe/probe.mark"), "").unwrap();
    fs::write(
        dir.join("projects/probe/probe-out/data"),
        vec![1u8; 8 << 10],
    )
    .unwrap();
    rule_file(
        &dir,
        "zig.toml",
        &rule_toml(&Rule {
            command_only: true,
            markers: vec!["probe.mark".into()],
            dirs: vec!["probe-out".into()],
            ..zig()
        })
        .unwrap(),
    );

    let state = app
        .scan(Some(dir.join("projects").display().to_string()))
        .unwrap();
    let summary = state.summary.unwrap();
    let zig_out = app
        .list_candidates()
        .unwrap()
        .into_iter()
        .find(|c| c.rule_id == "myzig")
        .unwrap();
    assert!(zig_out.report_only && zig_out.size >= 8 << 10);
    let zig = app.list_candidates().unwrap();
    assert_eq!(summary.candidates, 2);
    assert_eq!(
        summary.cleanable_bytes,
        zig.iter().find(|c| c.rule_id == "zig").unwrap().size,
        "report-only bytes are not cleanable"
    );

    let vm = app
        .list_caches()
        .unwrap()
        .into_iter()
        .find(|c| c.rule_id == "virtualbox-vms")
        .unwrap();
    assert_eq!(vm.path, vms.display().to_string());
    assert!(vm.size >= 64 << 10, "the path and the size are shown");
    assert!(vm.report_only && vm.clean_cmd.is_none() && !vm.bulk_selectable());
    assert_eq!(vm.cleanable_bytes(), 0);
    assert_eq!(state_of(&app, "virtualbox-vms").0, RuleState::ReportOnly);

    for path in [&vm.path, &zig_out.path] {
        for method in [dclean_core::Method::Trash, dclean_core::Method::Delete] {
            let result = app.clean(std::slice::from_ref(path), method);
            assert!(!result[0].ok, "{path} was cleaned");
        }
        assert!(app.run_clean_command(path).is_err());
        assert!(std::path::Path::new(path).is_dir(), "{path} is gone");
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rules_verified_partial_preview_shows_a_match_while_the_scan_runs() {
    use std::sync::{Arc, Mutex, mpsc};
    use std::time::Duration;

    let dir = dunce::canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("dclean-verified-partial-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    // Carthage shipped off before its check; it is on now and matches next to a Cartfile.
    fs::create_dir_all(dir.join("projects/ios/Carthage/Build")).unwrap();
    fs::write(dir.join("projects/ios/Cartfile"), "").unwrap();
    fs::write(dir.join("projects/ios/Carthage/Build/lib"), vec![1u8; 4096]).unwrap();
    fs::create_dir_all(dir.join("config")).unwrap();
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let emit: crate::Emit = Arc::new(move |e| {
        let _ = tx.lock().unwrap().send(e);
    });
    // The home caches stay out of the scan.
    let config = dclean_core::Config {
        protected: vec!["~".into()],
        ..Default::default()
    };
    let app = crate::test_app(config, dir.join("config"), emit);
    // Each measure waits, so the scan still runs after its previews.
    app.lock().measure = Arc::new(|path, mounts, cancel| {
        std::thread::sleep(Duration::from_millis(500));
        dclean_core::measure_in(path, mounts, cancel)
    });
    app.start_scan(Some(dir.join("projects").display().to_string()))
        .unwrap();

    let next = || rx.recv_timeout(Duration::from_secs(10)).unwrap();
    let preview = loop {
        if let crate::Event::ScanFound(c) = next() {
            break c;
        }
    };
    assert_eq!(preview.rule_id, "carthage");
    let state = app.get_state();
    assert!(state.scanning, "the scan ended before the preview was read");
    assert!(state.summary.is_none(), "a running scan has no final total");
    let listed = app.list_candidates().unwrap();
    assert!(listed.iter().any(|c| c.path == preview.path), "{listed:?}");
    assert!(
        !app.clean(
            std::slice::from_ref(&preview.path),
            dclean_core::Method::Trash
        )[0]
        .ok,
        "a preview cannot be cleaned"
    );
    // The total of the running scan counts the preview; the UI marks it as partial while
    // `scanning` is true.
    let progress = loop {
        if let crate::Event::ScanProgress(p) = next() {
            break p;
        }
    };
    assert!(progress.candidates >= 1 && progress.cleanable_bytes > 0);

    let ended = loop {
        if let crate::Event::ScanEnded(s) = next() {
            break s;
        }
    };
    assert!(!ended.scanning && ended.summary.is_some());
    assert_eq!(state_of(&app, "carthage").0, RuleState::Found);
    fs::remove_dir_all(dir).unwrap();
}
