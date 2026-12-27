use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

const JSON: &str = "--diagnostic-format=json";

fn failure(path: &Path, args: &[&str]) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_meros-collections"))
        .arg(JSON)
        .arg(path)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let line = String::from_utf8(output.stderr).unwrap();
    assert!(
        line.ends_with('\n') && line.lines().count() == 1,
        "{line:?}"
    );
    assert!(!line.contains("private"), "{line:?}");
    serde_json::from_str(&line).unwrap()
}

#[test]
fn arguments_win_over_io_syntax_and_duplicate_items() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("private\".toml");
    for text in [
        None,
        Some("private="),
        Some("collections=['c','c']\nfiles=[]"),
    ] {
        if let Some(text) = text {
            fs::write(&file, text).unwrap();
        }
        for args in [
            &["private-chekc", "."][..],
            &["withdraw", "x"],
            &["impact", "c"],
            &["direct", "x", "extra"],
            &["union", "bad", "x", "y"],
        ] {
            let diagnostic = failure(&file, args);
            assert_eq!(diagnostic["stage"], "arguments");
            assert_eq!(diagnostic["action"], "fix_arguments");
            assert_eq!(diagnostic["code"], "collections.usage");
        }
    }
}

#[test]
fn duplicate_locations_are_typed_and_use_the_first_matching_declaration() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("private.toml");
    for (collections, files, first, duplicate) in [
        (
            "'a','private','b','private'",
            "",
            ("collection", 1),
            ("collection", 3),
        ),
        ("'a','private'", "'private'", ("collection", 1), ("file", 0)),
        ("'a'", "'private','b','private'", ("file", 0), ("file", 2)),
    ] {
        fs::write(
            &file,
            format!("collections=[{collections}]\nfiles=[{files}]"),
        )
        .unwrap();
        assert_eq!(
            failure(&file, &["check", "."]),
            json!({
                "code":"collections.duplicate_item", "stage":"manifest", "action":"edit_manifest",
                "command":"check", "first":{"kind":first.0,"index":first.1},
                "duplicate":{"kind":duplicate.0,"index":duplicate.1}
            })
        );
    }
}

#[test]
fn withdrawals_stop_at_the_first_failure_without_partial_output() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("private.toml");
    let base = "collections=['private']\nfiles=['f']\nrecords.y=['private','f']\n";
    for present in [false, true] {
        let text = format!(
            "{base}{}",
            if present {
                "records.x=['private','f']"
            } else {
                ""
            }
        );
        fs::write(&file, &text).unwrap();
        for cmd in ["impact", "impact-check"] {
            for prefix in [false, true] {
                let mut args = vec![cmd, "private"];
                if prefix {
                    args.push("y");
                }
                args.extend(["x", "x", "private-missing"]);
                let step = 1 + usize::from(prefix);
                let expected = if present {
                    json!({"code":"collections.repeated_withdrawal","stage":"withdraw",
                        "action":"remove_duplicate","command":cmd,"step":step+1,"first_step":step})
                } else {
                    json!({"code":"collections.missing_record","stage":"withdraw",
                        "action":"check_record","command":cmd,"step":step})
                };
                assert_eq!(failure(&file, &args), expected);
            }
        }
        assert_eq!(fs::read_to_string(&file).unwrap(), text);
    }
}

#[test]
fn successful_json_mode_keeps_data_and_literal_record_names() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("private.toml");
    fs::write(
        &path,
        format!("collections=['c']\nfiles=['f']\nrecords.'{JSON}'=['c','f']"),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_meros-collections"))
        .arg(&path)
        .args([JSON, "impact-check", "c", JSON])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    assert_eq!(output.stdout, format!("{JSON}\tlost\tf\n").as_bytes());
    assert_eq!(
        failure(&path, &[JSON, "direct", "c"])["code"],
        "collections.usage"
    );
}

#[test]
fn read_parse_and_operation_failures_do_not_export_local_context() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("private.toml");
    let args = ["direct", "private\n\"name"];
    assert_eq!(failure(&path, &args)["code"], "collections.read_failed");
    fs::write(&path, "private='unterminated").unwrap();
    assert_eq!(
        failure(&path, &args)["code"],
        "collections.invalid_manifest"
    );
    fs::write(&path, "collections=['a']\nfiles=[]").unwrap();
    assert_eq!(
        failure(&path, &args),
        json!({
            "command":"direct","code":"collections.unknown_item","stage":"query","action":"check_item"
        })
    );
}

#[cfg(unix)]
#[test]
fn option_is_parsed_before_argument_decoding() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let path = Path::new(OsStr::from_bytes(b"private\xff"));
    assert_eq!(
        failure(path, &["check", "."])["code"],
        "collections.invalid_encoding"
    );
}
