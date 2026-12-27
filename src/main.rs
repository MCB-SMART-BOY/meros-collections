mod catalog;
mod diagnostic;
mod error;

use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use catalog::{Catalog, Manifest};
use diagnostic::Failure;
use error::Error;

const JSON: &str = "--diagnostic-format=json";

const USAGE: &str = "\
meros-collections [--diagnostic-format=json] <清单.toml> <命令> <参数>
  check <根目录>                        检查清单中的文件
  direct <集合>                         查看直接成员
  reachable <集合>                      展开所有可达集合和文件
  files <集合>                          只列可达文件
  parents <集合或文件>                  反查直接所属集合
  records <集合>                        查看每条收录记录及其成员
  owners <文件>                         列出负责该文件的集合
  managed <集合>                        列出该集合负责的文件
  union <direct|files> <A> <B>          并集
  intersection <direct|files> <A> <B>   交集
  difference <direct|files> <A> <B>     差集 A 减 B
  path <集合> <集合或文件>              沿收录记录找一条最短路径
  impact <集合> <记录名>...             模拟逐条撤回，显示每步失去的文件
  impact-check <集合> <记录名>...       同上，每步按清单独立重算并核对
  withdraw <记录名> <新清单>            撤回一次收录，写入新文件

meros-collections catalog.toml intersection direct docs release
meros-collections catalog.toml impact release quick-start front-page manuals";

/// Finish the write beside the requested output. A competing creator wins
/// without being overwritten, even if it appears during the write.
fn save_new(
    destination: &Path,
    write: impl FnOnce(&mut fs::File) -> io::Result<()>,
) -> Result<(), Failure> {
    let parent = destination.parent().unwrap_or(Path::new("."));
    let mut builder = tempfile::Builder::new();
    builder.prefix(".meros-collections-");
    #[cfg(unix)]
    {
        // Keep the same umask-filtered permissions as File::create_new.
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o666));
    }
    let cleanup = |primary, pending: tempfile::NamedTempFile| match pending.close() {
        Ok(()) => primary,
        Err(cleanup) => Failure::Cleanup {
            primary: Box::new(primary),
            cleanup,
        },
    };
    let mut pending = builder.tempfile_in(parent).map_err(Failure::Prepare)?;
    if let Err(error) = write(pending.as_file_mut()).and_then(|()| pending.as_file().sync_all()) {
        return Err(cleanup(Failure::Prepare(error), pending));
    }
    if let Err(err) = pending.persist_noclobber(destination) {
        let primary = if err.error.kind() == io::ErrorKind::AlreadyExists {
            Failure::Exists(err.error)
        } else {
            Failure::Publish(err.error)
        };
        return Err(cleanup(primary, err.file));
    }
    Ok(())
}

fn execute(args: &[String]) -> Result<Vec<String>, Failure> {
    if args
        .first()
        .is_some_and(|arg| arg.starts_with("--diagnostic-format="))
    {
        return Err(Error::Usage.into());
    }
    let [path, command, name, rest @ ..] = args else {
        return match args {
            [opt] if opt == "-h" || opt == "--help" => Ok(vec![USAGE.to_owned()]),
            [opt] if opt == "--version" => Ok(vec![format!(
                "meros-collections {}",
                env!("CARGO_PKG_VERSION")
            )]),
            _ => Err(Error::Usage.into()),
        };
    };

    // Only a valid command, arity and set mode may trigger manifest I/O.
    let load = || {
        let text = fs::read_to_string(path).map_err(Failure::Read)?;
        let manifest = Manifest::parse(&text).map_err(Failure::Manifest)?;
        let catalog = Catalog::build(&manifest).map_err(Failure::Manifest)?;
        Ok::<_, Failure>((catalog, manifest, text))
    };
    let rows = match (command.as_str(), rest) {
        ("check", []) => vec![load()?.0.check(Path::new(name))?],
        ("path", [target]) => load()?.0.path(name, target)?,
        ("union" | "intersection" | "difference", [a, b])
            if matches!(name.as_str(), "direct" | "files") =>
        {
            load()?.0.combine(command, name, a, b)?
        }
        ("impact" | "impact-check", [_, ..]) => {
            let (catalog, manifest, _) = load()?;
            catalog.impact(name, rest, (command == "impact-check").then_some(manifest))?
        }
        ("withdraw", [destination]) => {
            let (mut catalog, manifest, text) = load()?;
            let retained = catalog.withdraw(name)?.retained;
            let edited = manifest.without_record(&text, name)?;
            save_new(Path::new(destination), |file| {
                file.write_all(edited.as_bytes())
            })?;
            vec![format!("withdrawn {name} direct={retained}")]
        }
        ("direct" | "reachable" | "files" | "parents" | "records" | "owners" | "managed", []) => {
            load()?.0.query(command, name)?
        }
        _ => return Err(Error::Usage.into()),
    };
    Ok(rows)
}

fn run(args: &[String], mut output: impl Write) -> Result<(), Failure> {
    let rows = execute(args)?;
    rows.iter()
        .try_for_each(|row| writeln!(output, "{row}"))
        .and_then(|()| output.flush())
        .map_err(if args.get(1).is_some_and(|cmd| cmd == "withdraw") {
            Failure::Receipt
        } else {
            Failure::Output
        })
}

fn main() -> ExitCode {
    let mut raw: Vec<_> = env::args_os().skip(1).collect();
    // Leave positional names after the command untouched.
    let option = raw.iter().take(2).position(|arg| arg == JSON);
    if let Some(index) = option {
        raw.remove(index);
    }
    let args = raw
        .into_iter()
        .map(|arg| arg.into_string().map_err(|_| Failure::Encoding))
        .collect::<Result<Vec<_>, _>>();
    let mut command = None;
    let failure = match args {
        Ok(ref args) => match run(args, io::stdout().lock()) {
            Ok(()) => return ExitCode::SUCCESS,
            Err(error @ Failure::Operation(Error::Usage)) => error,
            Err(error) => {
                command = args.get(1).map(String::as_str);
                error
            }
        },
        Err(error) => error,
    };
    let mut stderr = io::stderr().lock();
    if option.is_some() {
        let _ = writeln!(stderr, "{}", failure.diagnostic(command));
    } else {
        let _ = writeln!(stderr, "meros-collections: {failure}");
    }
    ExitCode::FAILURE
}

#[test]
fn interrupted_write_leaves_the_destination_available_for_retry()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let dest = dir.path().join("result.toml");
    let error = save_new(&dest, |file| {
        file.write_all(b"partial")?;
        assert!(!dest.try_exists()?);
        Err(io::ErrorKind::StorageFull.into())
    })
    .unwrap_err();
    assert!(matches!(error, Failure::Prepare(e) if e.kind() == io::ErrorKind::StorageFull));
    assert_eq!(fs::read_dir(dir.path())?.count(), 0);
    save_new(&dest, |file| file.write_all(b"complete"))?;
    assert_eq!(fs::read(dest)?, b"complete");
    Ok(())
}

#[test]
fn receipt_failure_preserves_the_saved_catalog() {
    struct ClosedPipe;
    impl Write for ClosedPipe {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("result.toml");
    let args = [
        "catalog.toml",
        "withdraw",
        "quick-start",
        dest.to_str().unwrap(),
    ]
    .map(str::to_owned);
    let failure = run(&args, ClosedPipe).unwrap_err();
    assert!(
        matches!(&failure, Failure::Receipt(source) if source.kind() == io::ErrorKind::BrokenPipe)
    );
    let diagnostic = failure.diagnostic(Some("withdraw"));
    assert_eq!(diagnostic["outcome"], "saved");
    assert_eq!(diagnostic["action"], "inspect_destination");
    let saved = fs::read_to_string(&dest).unwrap();
    let expected = include_str!("../catalog.toml");
    assert_eq!(
        saved,
        Manifest::parse(expected)
            .unwrap()
            .without_record(expected, "quick-start")
            .unwrap()
    );
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[cfg(unix)]
#[test]
fn cleanup_warning_does_not_replace_the_failed_write() {
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("result.toml");
    let failure = save_new(&dest, |_| {
        let pending = fs::read_dir(dir.path())?.next().unwrap()?.path();
        fs::remove_file(&pending)?;
        fs::create_dir(&pending)?;
        Err(io::ErrorKind::StorageFull.into())
    })
    .unwrap_err();
    let value = failure.diagnostic(Some("withdraw"));
    assert_eq!(value["code"], "collections.write_failed");
    assert_eq!(value["outcome"], "not_saved");
    assert_eq!(value["warning"], "collections.cleanup_failed");
    let Failure::Cleanup { primary, .. } = failure else {
        panic!()
    };
    assert!(matches!(*primary, Failure::Prepare(e) if e.kind() == io::ErrorKind::StorageFull));
    assert!(!dest.exists());
}

#[test]
fn uncertain_publish_exposes_neither_raw_source_nor_retry_advice() {
    let failure = Failure::Publish(io::Error::other("private"));
    assert_eq!(
        failure.diagnostic(Some("withdraw")),
        serde_json::json!({
            "command":"withdraw","code":"collections.save_failed","stage":"save",
            "outcome":"unknown","action":"inspect_destination"
        })
    );
}
