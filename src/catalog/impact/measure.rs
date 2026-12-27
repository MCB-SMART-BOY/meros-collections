//! Optional, local release comparison. Git reads the named trees without
//! switching any checkout. Only the filing and ownership rules are synthetic.

use super::*;
use std::{env, fmt::Write, path::PathBuf, process::Command, time::Instant};

type BenchResult<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn fixture() -> BenchResult<String> {
    let projects = PathBuf::from(env::var_os("MEROS_PROJECTS").ok_or("set MEROS_PROJECTS")?);
    let mut files = Vec::new();
    let mut records = String::from("[records]\n");
    let mut n = 0;
    for (repo, tag) in [
        ("meros", "v0.4.2"),
        ("mcbtodo", "v0.7.2"),
        ("meros-repo-index", "v0.2.1"),
        ("meros-collections", "v0.1.0"),
    ] {
        let tree = Command::new("git")
            .current_dir(projects.join(repo))
            .args(["ls-tree", "-rz", "--name-only", tag])
            .output()?;
        if !tree.status.success() {
            return Err(format!("cannot read {repo} at {tag}").into());
        }
        writeln!(records, "repo{n} = ['release', '{repo}']")?;
        n += 1;
        for path in std::str::from_utf8(&tree.stdout)?.split_terminator('\0') {
            let file = format!("{repo}/{path}");
            writeln!(records, "p{n} = ['{repo}', {file:?}]")?;
            files.push(file);
            n += 1;
        }
        writeln!(records, "readme{n} = ['docs', '{repo}/README.md']")?;
        n += 1;
    }
    assert_eq!(files.len(), 1404);
    Ok(format!(
        r#"
        collections = ['meros','mcbtodo','meros-repo-index','meros-collections','docs','release','editors','owners']
        files = {files:?}
        {records}
        guide = ['release','meros/README.md']
        quick = ['release','meros/README.md']
        docs = ['release','docs']
        back = ['docs','release']
        self = ['docs','docs']
        [owners]
        "meros/README.md" = ['editors','owners']
    "#
    ))
}

fn expand(store: &Store, root: ObjectId) -> Result<BTreeSet<ObjectId>> {
    let mut files = store.reachable(root)?;
    files.retain(|&id| !store.is_scope(id));
    Ok(files)
}

#[test]
#[ignore = "timing requires MEROS_PROJECTS with the four tagged repositories"]
fn measure_coverage() -> BenchResult<()> {
    let text = fixture()?;
    for (keys, lost_files) in [
        (vec!["p1".to_owned()], 1),
        ((1..=256).map(|i| format!("p{i}")).collect(), 255),
        (vec!["repo436".to_owned()], 944),
    ] {
        let mut samples: [Vec<u128>; 4] = Default::default();
        for round in 0..16 {
            let mut expected = None;
            for incremental in [round % 2 == 0, round % 2 != 0] {
                let mut catalog = Catalog::parse(&text)?;
                let root = catalog.collection("release")?;
                let mut outputs = Vec::with_capacity(keys.len());
                let start = Instant::now();
                let (setup, changes) = if incremental {
                    let mut coverage = Coverage::new(&catalog.store, root)?;
                    let setup = start.elapsed();
                    let clock = Instant::now();
                    for key in &keys {
                        let change = catalog.withdraw(key)?;
                        outputs.push(coverage.removed(&catalog.store, change)?);
                    }
                    (setup, clock.elapsed())
                } else {
                    let mut previous = expand(&catalog.store, root)?;
                    let setup = start.elapsed();
                    let clock = Instant::now();
                    for key in &keys {
                        catalog.withdraw(key)?;
                        let next = expand(&catalog.store, root)?;
                        outputs.push(previous.difference(&next).copied().collect());
                        previous = next;
                    }
                    (setup, clock.elapsed())
                };
                // Each algorithm builds its own store. Compare stable paths
                // after the timed interval, never local IDs across stores.
                let names = outputs
                    .into_iter()
                    .map(|lost| catalog.labels(lost, true))
                    .collect::<Result<Vec<_>>>()?;
                assert_eq!(names.iter().map(Vec::len).sum::<usize>(), lost_files);
                assert_eq!(&names, expected.get_or_insert_with(|| names.clone()));
                if round > 0 {
                    let offset = if incremental { 0 } else { 2 };
                    samples[offset].push(setup.as_nanos());
                    samples[offset + 1].push(changes.as_nanos());
                }
            }
        }
        let times = samples.map(|mut ns| {
            ns.sort_unstable();
            ns[ns.len() / 2]
        });
        println!(
            "{} × {}, lost {lost_files}, median ns [incremental setup, changes, full setup, changes] {times:?}",
            keys[0],
            keys.len()
        );
    }
    Ok(())
}
