use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn run(path: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_meros-collections"))
        .arg(path)
        .args(args)
        .output()
        .unwrap()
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

fn rejects(path: &Path, args: &[&str]) {
    let output = run(path, args);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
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
    rejects(file, &["direct", "README.md"]);
    rejects(file, &["owners", "release"]);
    rejects(file, &["parents", "missing"]);
    rejects(file, &["withdraw", "front-page"]);
    rejects(file, &["unknown", "release"]);
}

#[test]
fn withdrawal_writes_only_a_new_catalog_and_reload_matches_the_report() {
    let dir = std::env::temp_dir().join(format!("meros-collections-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let source = dir.join("original.toml");
    let one = dir.join("one.toml");
    let two = dir.join("two.toml");
    let original = include_str!("../catalog.toml");
    fs::write(&source, original).unwrap();
    let first = one.to_str().unwrap();
    let second = two.to_str().unwrap();

    rejects(&source, &["check", dir.to_str().unwrap()]);
    rejects(&source, &["withdraw", "absent", first]);
    assert!(!one.exists());
    rejects(
        &source,
        &["withdraw", "quick-start", source.to_str().unwrap()],
    );
    assert_eq!(
        query(&source, &["withdraw", "quick-start", first]),
        "withdrawn quick-start direct=true\n"
    );
    rejects(&source, &["withdraw", "front-page", first]);
    assert_eq!(fs::read_to_string(&source).unwrap(), original);
    let records = query(&one, &["records", "release"]);
    assert!(records.contains("front-page\tREADME.md\n"));
    assert!(!records.contains("quick-start"));
    assert_eq!(query(&one, &["parents", "README.md"]), "docs\nrelease\n");

    assert_eq!(
        query(&one, &["withdraw", "front-page", second]),
        "withdrawn front-page direct=false\n"
    );
    assert_eq!(query(&two, &["parents", "README.md"]), "docs\n");
    assert_eq!(
        query(&two, &["path", "release", "README.md"]),
        "release\tmanuals\tdocs\ndocs\toverview\tREADME.md\n"
    );
    assert_eq!(
        query(&two, &["files", "release"]),
        query(&source, &["files", "release"])
    );
    assert_eq!(query(&two, &["owners", "README.md"]), "docs\nmaintainers\n");
    fs::remove_dir_all(dir).unwrap();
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
    rejects(file, &["union", "files", "release", "README.md"]);
    rejects(file, &["union", "owners", "release", "docs"]);
    rejects(file, &["intersection", "release", "docs"]);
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
    rejects(file, &["path", "docs", "missing"]);
    rejects(file, &["path", "README.md", "docs"]);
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
        rejects(file, &[cmd, "release"]);
        rejects(file, &[cmd, "release", "terms", "terms"]);
        rejects(file, &[cmd, "release", "terms", "missing"]);
        rejects(file, &[cmd, "README.md", "terms"]);
    }
    assert_eq!(fs::read(file).unwrap(), original);
}
