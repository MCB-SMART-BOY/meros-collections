use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn run(path: &Path, args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_meros-collections"));
    if path.is_absolute() {
        // Resolve fixture-relative paths against the copies, including during withdrawals.
        command.current_dir(path.parent().unwrap());
    }
    command.arg(path).args(args).output().unwrap()
}

fn query(path: &Path, args: &[&str]) -> String {
    let output = run(path, args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    String::from_utf8(output.stdout).unwrap()
}

fn rejects(path: &Path, args: &[&str], reason: &str) {
    let output = run(path, &[&["--diagnostic-format=json"][..], args].concat());
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let value: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(value["code"], format!("collections.{reason}"), "{args:?}");
}

#[test]
fn repository_catalog_separates_membership_reachability_and_management() {
    let file = Path::new("catalog.toml");
    assert_eq!(
        query(file, &["check", "."]),
        "ok collections=4 files=6 records=10 assignments=5\n"
    );
    assert_eq!(
        query(file, &["direct", "release"]),
        "collection docs\ncollection licenses\nfile Cargo.toml\nfile README.md\n"
    );
    assert_eq!(
        query(file, &["reachable", "release"]),
        "collection docs\ncollection licenses\ncollection release\nfile CHANGELOG.md\nfile Cargo.toml\nfile LICENSE-APACHE\nfile LICENSE-MIT\nfile README.md\n"
    );
    assert_eq!(
        query(file, &["files", "release"]),
        "CHANGELOG.md\nCargo.toml\nLICENSE-APACHE\nLICENSE-MIT\nREADME.md\n"
    );
    assert_eq!(query(file, &["parents", "README.md"]), "docs\nrelease\n");
    assert_eq!(query(file, &["parents", "LICENSE-MIT"]), "licenses\n");
    assert_eq!(query(file, &["owners", "README.md"]), "docs\nmaintainers\n");
    assert_eq!(
        query(file, &["managed", "maintainers"]),
        "Cargo.toml\nREADME.md\nsrc/main.rs\n"
    );
    assert_eq!(query(file, &["direct", "maintainers"]), "");
    assert_eq!(query(file, &["parents", "src/main.rs"]), "");
    assert_eq!(
        query(file, &["records", "release"]),
        "front-page\tREADME.md\nmanifest\tCargo.toml\nmanuals\tdocs\nquick-start\tREADME.md\nterms\tlicenses\n"
    );
    rejects(file, &["direct", "README.md"], "expected_collection");
    rejects(file, &["owners", "release"], "expected_file");
    rejects(file, &["parents", "missing"], "unknown_item");
    rejects(file, &["withdraw", "front-page"], "usage");
    rejects(file, &["unknown", "release"], "usage");
}

fn check_reloaded_release(file: &Path, remaining: &[&str]) {
    let docs = remaining.contains(&"manuals");
    let front = remaining.contains(&"front-page");
    let quick = remaining.contains(&"quick-start");
    let direct = front || quick;
    let path = if front {
        "release\tfront-page\tREADME.md\n"
    } else if quick {
        "release\tquick-start\tREADME.md\n"
    } else if docs {
        "release\tmanuals\tdocs\ndocs\toverview\tREADME.md\n"
    } else {
        ""
    };
    assert_eq!(query(file, &["path", "release", "README.md"]), path);
    assert_eq!(
        query(file, &["parents", "README.md"]),
        if direct { "docs\nrelease\n" } else { "docs\n" }
    );
    assert_eq!(
        query(file, &["files", "release"]),
        if docs {
            "CHANGELOG.md\nCargo.toml\nLICENSE-APACHE\nLICENSE-MIT\nREADME.md\n"
        } else if direct {
            "Cargo.toml\nLICENSE-APACHE\nLICENSE-MIT\nREADME.md\n"
        } else {
            "Cargo.toml\nLICENSE-APACHE\nLICENSE-MIT\n"
        }
    );
    assert_eq!(query(file, &["owners", "README.md"]), "docs\nmaintainers\n");
    assert_eq!(
        query(file, &["managed", "maintainers"]),
        "Cargo.toml\nREADME.md\nsrc/main.rs\n"
    );
}

#[test]
fn withdrawals_preserve_originals_and_match_reloaded_catalogs_in_every_order() {
    let fixture = tempfile::tempdir().unwrap();
    let dir = fixture.path();
    let root = dir.to_str().unwrap();
    let source = dir.join("original.toml");
    let rejected = dir.join("rejected.toml");
    let original = include_bytes!("../catalog.toml");
    fs::write(&source, original).unwrap();
    rejects(&source, &["check", root], "path_missing");
    let mut protected = vec![(source.clone(), original.to_vec())];
    for name in [
        "README.md",
        "CHANGELOG.md",
        "Cargo.toml",
        "LICENSE-APACHE",
        "LICENSE-MIT",
        "src/main.rs",
    ] {
        let copy = dir.join(name);
        let bytes = fs::read(name).unwrap();
        fs::create_dir_all(copy.parent().unwrap()).unwrap();
        fs::write(&copy, &bytes).unwrap();
        protected.push((copy, bytes));
    }
    rejects(
        &source,
        &["withdraw", "absent", rejected.to_str().unwrap()],
        "missing_record",
    );
    assert!(!rejected.exists());
    for (path, _) in &protected {
        rejects(
            &source,
            &["withdraw", "quick-start", path.to_str().unwrap()],
            "destination_exists",
        );
    }

    let records = query(&source, &["records", "release"]);
    for (case, order) in [
        ["quick-start", "front-page", "manuals"],
        ["front-page", "quick-start", "manuals"],
        ["quick-start", "manuals", "front-page"],
        ["front-page", "manuals", "quick-start"],
        ["manuals", "quick-start", "front-page"],
        ["manuals", "front-page", "quick-start"],
    ]
    .into_iter()
    .enumerate()
    {
        let mut current = source.clone();
        let mut expected = String::new();
        for (step, &key) in order.iter().enumerate() {
            let next = dir.join(format!("{case}-{step}.toml"));
            let destination = next.to_str().unwrap();
            let remaining = &order[step + 1..];
            let retained = key != "manuals" && remaining.iter().any(|&k| k != "manuals");
            assert_eq!(
                query(&current, &["withdraw", key, destination]),
                format!("withdrawn {key} direct={retained}\n")
            );
            protected.push((next.clone(), fs::read(&next).unwrap()));
            rejects(
                &current,
                &["withdraw", key, destination],
                "destination_exists",
            );
            rejects(
                &next,
                &["withdraw", key, rejected.to_str().unwrap()],
                "missing_record",
            );
            assert!(!rejected.exists());
            assert_eq!(
                query(&next, &["check", root]),
                format!(
                    "ok collections=4 files=6 records={} assignments=5\n",
                    9 - step
                )
            );
            let wanted: String = records
                .split_inclusive('\n')
                .filter(|row| !order[..=step].contains(&row.split_once('\t').unwrap().0))
                .collect();
            assert_eq!(query(&next, &["records", "release"]), wanted);
            check_reloaded_release(&next, remaining);

            // Only manuals supplies CHANGELOG. Any of the three supplies README.
            if key == "manuals" {
                expected.push_str("manuals\tlost\tCHANGELOG.md\n");
            } else if !remaining.is_empty() {
                expected.push_str(&format!("{key}\tunchanged\n"));
            }
            if remaining.is_empty() {
                expected.push_str(&format!("{key}\tlost\tREADME.md\n"));
            }
            current = next;
        }
        for cmd in ["impact", "impact-check"] {
            let [a, b, c] = order;
            assert_eq!(query(&source, &[cmd, "release", a, b, c]), expected);
            rejects(
                &source,
                &[cmd, "release", a, b, c, a],
                "repeated_withdrawal",
            );
        }
        for (path, bytes) in &protected {
            assert_eq!(
                &fs::read(path).unwrap(),
                bytes,
                "changed {}",
                path.display()
            );
        }
    }
    assert_eq!(fs::read_dir(dir).unwrap().count(), protected.len());
}

#[test]
fn competing_withdrawals_publish_one_complete_catalog_without_overwriting_links() {
    let fixture = tempfile::tempdir().unwrap();
    let dir = fixture.path();
    let source = dir.join("catalog.toml");
    let original = include_bytes!("../catalog.toml");
    fs::write(&source, original).unwrap();
    fs::hard_link(&source, dir.join("alias")).unwrap();
    rejects(
        &source,
        &["withdraw", "quick-start", "alias"],
        "destination_exists",
    );
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("missing", dir.join("dangling")).unwrap();
        rejects(
            &source,
            &["withdraw", "quick-start", "dangling"],
            "destination_exists",
        );
        assert_eq!(
            fs::read_link(dir.join("dangling")).unwrap(),
            Path::new("missing")
        );
        assert!(!dir.join("missing").exists());
    }

    let before = fs::read_dir(dir).unwrap().count();
    let writers: Vec<_> = (0..4)
        .map(|_| {
            Command::new(env!("CARGO_BIN_EXE_meros-collections"))
                .current_dir(dir)
                .args(["catalog.toml", "withdraw", "quick-start", "saved.toml"])
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    let mut successes = 0;
    for writer in writers {
        let output = writer.wait_with_output().unwrap();
        if output.status.success() {
            successes += 1;
            assert_eq!(output.stdout, b"withdrawn quick-start direct=true\n");
            assert!(output.stderr.is_empty());
        } else {
            assert_eq!(output.status.code(), Some(1));
            assert!(output.stdout.is_empty());
            assert!(!output.stderr.is_empty());
        }
    }
    assert_eq!(successes, 1);
    check_reloaded_release(&dir.join("saved.toml"), &["front-page", "manuals"]);
    assert_eq!(fs::read(&source).unwrap(), original);
    assert_eq!(fs::read(dir.join("alias")).unwrap(), original);
    assert_eq!(fs::read_dir(dir).unwrap().count(), before + 1);
}

#[test]
fn set_queries_choose_direct_members_or_recursively_reachable_files() {
    let file = Path::new("catalog.toml");
    assert_eq!(
        query(file, &["union", "direct", "docs", "release"]),
        "collection docs\ncollection licenses\ncollection release\nfile CHANGELOG.md\nfile Cargo.toml\nfile README.md\n"
    );
    assert_eq!(
        query(file, &["intersection", "direct", "docs", "release"]),
        "file README.md\n"
    );
    assert_eq!(
        query(file, &["difference", "direct", "docs", "release"]),
        "collection release\nfile CHANGELOG.md\n"
    );
    let release = query(file, &["files", "release"]);
    assert_eq!(
        query(file, &["union", "files", "maintainers", "docs"]),
        release
    );
    assert_eq!(
        query(file, &["intersection", "files", "docs", "release"]),
        release
    );
    assert_eq!(
        query(file, &["difference", "files", "release", "licenses"]),
        "CHANGELOG.md\nCargo.toml\nREADME.md\n"
    );
    assert_eq!(
        query(file, &["difference", "files", "licenses", "release"]),
        ""
    );
    rejects(
        file,
        &["union", "files", "release", "README.md"],
        "expected_collection",
    );
    rejects(file, &["union", "owners", "release", "docs"], "usage");
    rejects(file, &["intersection", "release", "docs"], "usage");
}

#[test]
fn one_shortest_path_uses_record_names_and_ignores_management() {
    let file = Path::new("catalog.toml");
    assert_eq!(
        query(file, &["path", "release", "README.md"]),
        "release\tfront-page\tREADME.md\n"
    );
    assert_eq!(
        query(file, &["path", "docs", "LICENSE-MIT"]),
        "docs\tdownloads\trelease\nrelease\tterms\tlicenses\nlicenses\tmit\tLICENSE-MIT\n"
    );
    assert_eq!(
        query(file, &["path", "docs", "docs"]),
        "docs\tdownloads\trelease\nrelease\tmanuals\tdocs\n"
    );
    assert_eq!(query(file, &["path", "release", "src/main.rs"]), "");
    assert_eq!(query(file, &["path", "maintainers", "README.md"]), "");
    rejects(file, &["path", "docs", "missing"], "unknown_item");
    rejects(file, &["path", "README.md", "docs"], "expected_collection");
}

#[test]
fn impact_only_reports_files_lost_at_each_step_and_never_saves() {
    let file = Path::new("catalog.toml");
    let original = fs::read(file).unwrap();
    for cmd in ["impact", "impact-check"] {
        assert_eq!(
            query(
                file,
                &[
                    cmd,
                    "release",
                    "quick-start",
                    "front-page",
                    "terms",
                    "manuals",
                    "downloads",
                    "mit"
                ]
            ),
            "quick-start\tunchanged\nfront-page\tunchanged\nterms\tlost\tLICENSE-APACHE\nterms\tlost\tLICENSE-MIT\nmanuals\tlost\tCHANGELOG.md\nmanuals\tlost\tREADME.md\ndownloads\tunchanged\nmit\tunchanged\n"
        );
        rejects(file, &[cmd, "release"], "usage");
        rejects(
            file,
            &[cmd, "release", "terms", "terms"],
            "repeated_withdrawal",
        );
        rejects(
            file,
            &[cmd, "release", "terms", "missing"],
            "missing_record",
        );
        rejects(file, &[cmd, "README.md", "terms"], "expected_collection");
    }
    assert_eq!(fs::read(file).unwrap(), original);
}

#[test]
fn readme_previews_a_withdrawal_without_touching_files() {
    let readme = include_str!("../README.md");
    let (_, example) = readme
        .split_once("cat > catalog.toml <<'TOML' &&\n")
        .unwrap();
    let (manifest, commands) = example.split_once("\nTOML\n").unwrap();
    let (command, output) = commands.split_once("\n```").unwrap();
    let (_, text) = output.split_once("```text\n").unwrap();
    let (expected, _) = text.split_once("```").unwrap();
    let args = command
        .trim()
        .strip_prefix("meros-collections catalog.toml ")
        .unwrap();
    let args: Vec<_> = args.split_whitespace().collect();
    assert_eq!(args.first(), Some(&"impact"));

    let scratch = tempfile::tempdir().unwrap();
    let file = scratch.path().join("catalog.toml");
    fs::write(&file, manifest).unwrap();
    assert_eq!(query(&file, &args), expected);
    assert_eq!(query(&file, &["files", "kit"]), "start.md\n");
    assert_eq!(fs::read_to_string(&file).unwrap(), manifest);
    assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 1);
}

#[test]
fn handbook_walkthrough_preserves_the_source_and_the_file() {
    let example = Path::new("examples/handbook/catalog.toml");
    let manifest = fs::read_to_string(example).unwrap();
    assert!(include_str!("../docs/handbook.md").contains(&manifest));
    assert_eq!(
        query(example, &["check", "examples/handbook"]),
        "ok collections=3 files=2 records=5 assignments=1\n"
    );
    let scratch = tempfile::tempdir().unwrap();
    for file in ["catalog.toml", "start.md", "faq.md"] {
        fs::copy(example.with_file_name(file), scratch.path().join(file)).unwrap();
    }
    let original = scratch.path().join("catalog.toml");
    let preview =
        "cover\tunchanged\nwelcome\tunchanged\nchapters\tlost\tfaq.md\nchapters\tlost\tstart.md\n";
    for command in ["impact", "impact-check"] {
        assert_eq!(
            query(&original, &[command, "kit", "cover", "welcome", "chapters"]),
            preview
        );
    }
    assert_eq!(
        query(&original, &["withdraw", "cover", "one.toml"]),
        "withdrawn cover direct=true\n"
    );
    let first = scratch.path().join("one.toml");
    assert_eq!(
        query(&first, &["withdraw", "welcome", "two.toml"]),
        "withdrawn welcome direct=false\n"
    );
    let second = scratch.path().join("two.toml");
    assert_eq!(
        query(&second, &["path", "kit", "start.md"]),
        "kit\tchapters\tbook\nbook\tintro\tstart.md\n"
    );
    assert_eq!(
        query(&second, &["withdraw", "chapters", "three.toml"]),
        "withdrawn chapters direct=false\n"
    );
    let third = scratch.path().join("three.toml");
    assert_eq!(query(&third, &["files", "kit"]), "");
    assert_eq!(query(&third, &["owners", "start.md"]), "editors\n");
    assert_eq!(query(&third, &["parents", "start.md"]), "book\n");
    rejects(
        &original,
        &["withdraw", "cover", "three.toml"],
        "destination_exists",
    );
    assert_eq!(
        query(&third, &["check", "."]),
        "ok collections=3 files=2 records=2 assignments=1\n"
    );
    assert_eq!(
        query(&second, &["impact-check", "kit", "intro"]),
        "intro\tlost\tstart.md\n"
    );
    assert_eq!(
        query(&second, &["withdraw", "intro", "review.toml"]),
        "withdrawn intro direct=false\n"
    );
    let review = scratch.path().join("review.toml");
    for collection in ["kit", "book"] {
        assert_eq!(query(&review, &["files", collection]), "faq.md\n");
    }
    assert_eq!(query(&review, &["owners", "start.md"]), "editors\n");
    assert_eq!(query(&second, &["files", "kit"]), "faq.md\nstart.md\n");
    assert_eq!(fs::read_to_string(original).unwrap(), manifest);
    for file in ["start.md", "faq.md"] {
        assert_eq!(
            fs::read(scratch.path().join(file)).unwrap(),
            fs::read(example.with_file_name(file)).unwrap()
        );
    }
}
