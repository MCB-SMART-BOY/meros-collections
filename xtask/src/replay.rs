//! Git supplies the independent path sets and blob IDs. The CLI only sees
//! a temporary catalog, so neither revision needs to be checked out.
use super::{Cli, Result, stdout};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::Path;
use std::process::{self, Command};
use std::{env, fs};

type Tree = BTreeMap<String, String>;
type Paths<'a> = BTreeSet<&'a str>;

fn tree(repo: &str, revision: &str) -> Result<Tree> {
    let git = |args: &[&str]| {
        let mut command = Command::new("git");
        // Git hooks can export GIT_DIR and other settings overriding -C.
        for (key, _) in env::vars_os() {
            if key.as_encoded_bytes().starts_with(b"GIT_") {
                command.env_remove(key);
            }
        }
        stdout(command.arg("-C").arg(repo).args(args))
    };
    let commit = git(&[
        "rev-parse",
        "--verify",
        "--end-of-options",
        &format!("{revision}^{{commit}}"),
    ])?;
    let data = git(&["ls-tree", "--full-tree", "-rz", commit.trim(), "--"])?;
    let mut files = Tree::new();
    for entry in data.split_terminator('\0') {
        let (meta, path) = entry.split_once('\t').ok_or("invalid git ls-tree entry")?;
        let (_, object) = meta.split_once(' ').ok_or("invalid git ls-tree mode")?;
        // A gitlink references a commit in another repository, not a file.
        if let Some(blob) = object.strip_prefix("blob ") {
            if path.contains(['\\', ':']) || path.contains(char::is_control) || path.trim() != path
            {
                return Err(format!("unsupported catalog path {path:?}").into());
            }
            files.insert(path.to_owned(), blob.to_owned());
        }
    }
    eprintln!("{revision} = {} ({} blobs)", commit.trim(), files.len());
    Ok(files)
}

fn impact(key: &str, files: &Paths<'_>) -> Vec<String> {
    if files.is_empty() {
        vec![format!("{key}\tunchanged")]
    } else {
        files
            .iter()
            .map(|path| format!("{key}\tlost\t{path}"))
            .collect()
    }
}

fn catalog(
    file: &Path,
    before: &Paths<'_>,
    after: &Paths<'_>,
    union: &Paths<'_>,
    sample: Option<&str>,
) -> Result<()> {
    // Colons reserve an unambiguous namespace for the synthetic collections.
    let quote = |path: &str| format!("\"{}\"", path.replace('"', "\\\""));
    let mut catalog = String::from(
        "collections = ['all:', 'before:', 'after:', 'before:files', 'after:files', 'release:', 'editors:']\nfiles = [\n",
    );
    for path in union {
        writeln!(catalog, "{},", quote(path))?;
    }
    catalog.push_str("]\n[records]\n");
    for (side, paths) in [("before", before), ("after", after)] {
        writeln!(catalog, "{side} = ['all:', '{side}:']")?;
        writeln!(catalog, "{side}-files = ['{side}:', '{side}:files']")?;
        writeln!(catalog, "{side}-back = ['{side}:files', '{side}:']")?;
        for (i, path) in paths.iter().enumerate() {
            writeln!(catalog, "{side}-{i} = ['{side}:files', {}]", quote(path))?;
        }
    }
    if let Some(path) = sample {
        writeln!(catalog, "versions = ['release:', 'all:']")?;
        for reason in ["front-page", "quick-start"] {
            writeln!(catalog, "{reason} = ['release:', {}]", quote(path))?;
        }
        writeln!(catalog, "[owners]")?;
        writeln!(catalog, "{} = ['release:', 'editors:']", quote(path))?;
    }
    fs::write(file, catalog)?;
    Ok(())
}

// A real path is included twice and reachable via at least one revision.
// Expected deltas come directly from Git path sets.
fn check_sample<'a>(cli: &Cli, file: &Path, path: &'a str, union: &Paths<'a>) -> Result<()> {
    let source = fs::read(file)?;
    let empty = Paths::new();
    let single = Paths::from([path]);
    let others = union - &single;
    for steps in [
        [
            ("quick-start", &empty),
            ("front-page", &empty),
            ("versions", union),
        ],
        [
            ("versions", &others),
            ("front-page", &empty),
            ("quick-start", &single),
        ],
    ] {
        let expected: Vec<_> = steps
            .iter()
            .flat_map(|(key, lost)| impact(key, lost))
            .collect();
        let [first, second, third] = steps.map(|(key, _)| key);
        for command in ["impact", "impact-check"] {
            cli.check(
                file,
                &[command, "release:", first, second, third],
                &expected,
            )?;
        }
    }

    let mut current = file.to_owned();
    for (record, retained) in [
        ("quick-start", true),
        ("front-page", false),
        ("versions", false),
    ] {
        let next = file.with_file_name(format!("{record}.toml"));
        cli.check(
            &current,
            &[
                "withdraw",
                record,
                next.to_str().ok_or("non-UTF-8 temporary path")?,
            ],
            [format!("withdrawn {record} direct={retained}")],
        )?;
        let detached = record == "versions";
        let mut direct = Vec::new();
        let mut records = Vec::new();
        if !detached {
            direct.push("collection all:".to_owned());
        }
        if retained {
            direct.push(format!("file {path}"));
            records.push(format!("front-page\t{path}"));
        }
        if !detached {
            records.push("versions\tall:".to_owned());
        }
        cli.check(&next, &["records", "release:"], records)?;
        cli.check(&next, &["direct", "release:"], direct)?;
        cli.check(
            &next,
            &["files", "release:"],
            if detached { &empty } else { union },
        )?;
        cli.check(&next, &["owners", path], ["editors:", "release:"])?;
        cli.check(&next, &["managed", "editors:"], [path])?;
        current = next;
    }
    if source != fs::read(file)? {
        return Err("withdrawal changed the input catalog".into());
    }
    Ok(())
}

fn verify(cli: &Cli, file: &Path, old: &Tree, new: &Tree) -> Result<()> {
    let before: Paths = old.keys().map(String::as_str).collect();
    let after: Paths = new.keys().map(String::as_str).collect();
    let shared = &before & &after;
    let union = &before | &after;
    let added = &after - &before;
    let removed = &before - &after;
    let changed: Vec<_> = shared
        .iter()
        .copied()
        .filter(|&path| old[path] != new[path])
        .collect();

    let sample = changed.first().or_else(|| shared.first());
    let probe = sample.or_else(|| union.first()).copied();
    catalog(file, &before, &after, &union, probe)?;
    cli.check(
        file,
        &["intersection", "direct", "before:", "after:"],
        [] as [&str; 0],
    )?;
    cli.check(
        file,
        &["intersection", "files", "before:", "after:"],
        &shared,
    )?;
    cli.check(file, &["union", "files", "before:", "after:"], &union)?;
    cli.check(
        file,
        &["difference", "files", "before:", "after:"],
        &removed,
    )?;
    cli.check(file, &["difference", "files", "after:", "before:"], &added)?;

    for (side, paths) in [("before", &before), ("after", &after)] {
        if let Some(path) = sample.or_else(|| paths.first()) {
            let i = paths.range(..*path).count();
            cli.check(
                file,
                &["path", &format!("{side}:"), path],
                [
                    format!("{side}:\t{side}-files\t{side}:files"),
                    format!("{side}:files\t{side}-{i}\t{path}"),
                ],
            )?;
        }
    }

    for (first, last, delta, rest) in [
        ("before", "after", &removed, &after),
        ("after", "before", &added, &before),
    ] {
        let mut expected = impact(first, delta);
        expected.extend(impact(last, rest));
        for command in ["impact", "impact-check"] {
            cli.check(file, &[command, "all:", first, last], &expected)?;
        }
    }
    if let Some(path) = probe {
        check_sample(cli, file, path, &union)?;
        eprintln!("verified parallel inclusions, reloaded withdrawals and owners for {path:?}");
    }
    println!(
        "before={} after={} shared={} unchanged={} changed={} added={} removed={} union={}",
        before.len(),
        after.len(),
        shared.len(),
        shared.len() - changed.len(),
        changed.len(),
        added.len(),
        removed.len(),
        union.len()
    );
    for path in added {
        println!("added\t{path}");
    }
    for path in removed {
        println!("removed\t{path}");
    }
    for path in changed {
        println!("changed\t{path}\t{}\t{}", old[path], new[path]);
    }
    println!("verified sets, membership paths and impact in both directions");
    Ok(())
}

fn compare(cli: &Cli, old: &Tree, new: &Tree) -> Result<()> {
    let dir = std::path::absolute(env::temp_dir())?
        .join(format!("meros-collections-replay-{}", process::id()));
    fs::create_dir(&dir)?;
    let result = verify(cli, &dir.join("catalog.toml"), old, new);
    fs::remove_dir_all(dir)?;
    result
}

pub fn run(cli: &Cli, repo: &str, before: &str, after: &str) -> Result<()> {
    compare(cli, &tree(repo, before)?, &tree(repo, after)?)
}

pub(super) fn check_fixtures(cli: &Cli) -> Result<()> {
    let mut old = Tree::new();
    old.insert("docs/\"说明\".md".into(), "one".into());
    old.insert("removed".into(), "two".into());
    let mut new = Tree::new();
    new.insert("docs/\"说明\".md".into(), "three".into());
    new.insert("added".into(), "four".into());
    compare(cli, &old, &new)?;
    compare(
        cli,
        &Tree::new(),
        &Tree::from([("only".into(), "blob".into())]),
    )?;
    compare(cli, &Tree::new(), &Tree::new())
}

#[test]
fn expected_losses_preserve_literal_paths_and_report_an_empty_delta() {
    assert_eq!(impact("versions", &Paths::new()), ["versions\tunchanged"]);
    assert_eq!(
        impact("versions", &Paths::from(["z", "docs/\"说明\".md", "a b"])),
        [
            "versions\tlost\ta b",
            "versions\tlost\tdocs/\"说明\".md",
            "versions\tlost\tz",
        ]
    );
}
