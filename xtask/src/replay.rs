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

fn catalog(file: &Path, before: &Paths<'_>, after: &Paths<'_>, union: &Paths<'_>) -> Result<()> {
    // Colons reserve an unambiguous namespace for the synthetic collections.
    let quote = |path: &str| format!("\"{}\"", path.replace('"', "\\\""));
    let mut catalog = String::from(
        "collections = ['all:', 'before:', 'after:', 'before:files', 'after:files']\nfiles = [\n",
    );
    for path in union {
        writeln!(catalog, "{},", quote(path))?;
    }
    catalog.push_str("]\n[records]\n");
    for (side, paths) in [("before", before), ("after", after)] {
        writeln!(catalog, "{side} = ['all:', '{side}:']")?;
        writeln!(catalog, "{side}-files = ['{side}:', '{side}:files']")?;
        for (i, path) in paths.iter().enumerate() {
            writeln!(catalog, "{side}-{i} = ['{side}:files', {}]", quote(path))?;
        }
    }
    fs::write(file, catalog)?;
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

    catalog(file, &before, &after, &union)?;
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

    let sample = changed.first().or_else(|| shared.first());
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

#[test]
fn replay_handles_quoted_paths_replacements_and_empty_trees() -> Result<()> {
    let mut old = Tree::new();
    old.insert("docs/\"说明\".md".into(), "one".into());
    old.insert("removed".into(), "two".into());
    let mut new = Tree::new();
    new.insert("docs/\"说明\".md".into(), "three".into());
    new.insert("added".into(), "four".into());
    compare(&Cli::Cargo, &old, &new)?;
    compare(&Cli::Cargo, &Tree::new(), &Tree::new())
}
