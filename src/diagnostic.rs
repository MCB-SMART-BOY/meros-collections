//! The protocol is an allowlist. Never serialize the error chain or arguments.
use std::{fmt, io};

use crate::error::Error;
use serde_json::{Value, json};

#[derive(thiserror::Error)]
pub enum Failure {
    #[error("请使用 UTF-8 命令行参数")]
    Encoding,
    #[error("读取清单失败，请核对路径、权限和 UTF-8 编码")]
    Read(#[source] io::Error),
    #[error("读取清单内容时失败，{0}")]
    Manifest(#[source] Error),
    #[error("{0}")]
    Operation(#[from] Error),
    #[error("尚未生成新清单，请检查目标目录、权限及可用空间")]
    Prepare(#[source] io::Error),
    #[error("目标已存在，请指定新文件名")]
    Exists(#[source] io::Error),
    #[error("无法确认新清单已生成，请先检查目标路径及已有文件")]
    Publish(#[source] io::Error),
    #[error("{primary}。临时文件清理也失败，请检查目标目录")]
    Cleanup {
        #[source]
        primary: Box<Failure>,
        cleanup: io::Error,
    },
    #[error("写入标准输出失败，请检查输出通道")]
    Output(#[source] io::Error),
    #[error("新清单已保存，回执输出失败，请检查目标文件，勿重复撤回")]
    Receipt(#[source] io::Error),
}

// Debug output can be copied into logs. Keep it independent of local Display
// text and the underlying source, including TOML snippets and I/O messages.
impl fmt::Debug for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.diagnostic(None), f)
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut facts = json!({});
        let (reason, _, _) = catalog_diagnostic(self, "catalog", &mut facts);
        write!(f, "{reason} {facts}")
    }
}

impl Failure {
    pub fn diagnostic(&self, command: Option<&str>) -> Value {
        use Failure::*;
        let mut out = json!({});
        let (reason, stage, action) = match self {
            Encoding => ("invalid_encoding", "arguments", "fix_arguments"),
            Read(_) => ("read_failed", "read", "check_manifest"),
            Prepare(_) => {
                out["outcome"] = json!("not_saved");
                ("write_failed", "save", "check_destination")
            }
            Exists(_) => {
                out["outcome"] = json!("not_saved");
                ("destination_exists", "save", "choose_new_destination")
            }
            Cleanup { primary, .. } => {
                let mut original = primary.diagnostic(command);
                original["warning"] = json!("collections.cleanup_failed");
                return original;
            }
            Publish(_) => {
                out["outcome"] = json!("unknown");
                ("save_failed", "save", "inspect_destination")
            }
            Output(_) => ("output_failed", "output", "check_output"),
            Receipt(_) => {
                out["outcome"] = json!("saved");
                ("receipt_failed", "output", "inspect_destination")
            }
            Operation(Error::Parse(_)) => ("edited_manifest_invalid", "verify", "report_issue"),
            Manifest(error) => catalog_diagnostic(error, "manifest", &mut out),
            Operation(error) => catalog_diagnostic(error, "query", &mut out),
        };
        out["code"] = json!(format!("collections.{reason}"));
        out["stage"] = json!(stage);
        out["action"] = json!(action);
        if let Some(command) = command {
            out["command"] = json!(command);
        }
        out
    }
}

fn catalog_diagnostic(
    error: &Error,
    stage: &'static str,
    out: &mut Value,
) -> (&'static str, &'static str, &'static str) {
    use Error::*;
    match error {
        Usage => ("usage", "arguments", "fix_arguments"),
        Parse(source) => {
            if let Some(span) = source.span() {
                out["byte_offset"] = json!(span.start);
            }
            ("invalid_manifest", "parse", "edit_manifest")
        }
        Edit(_) => ("edit_failed", "withdraw", "inspect_manifest"),
        DuplicateItem {
            first, duplicate, ..
        } => {
            out["first"] = json!(first);
            out["duplicate"] = json!(duplicate);
            ("duplicate_item", stage, "edit_manifest")
        }
        Binding(_) => ("binding_conflict", stage, "report_issue"),
        StrictEdge { role, source } => {
            out["role"] = json!(role);
            let reason = if source.relation.is_some() {
                "relation_failed"
            } else {
                "relation_table_failed"
            };
            (reason, "verify", "report_issue")
        }
        Store(_) => ("store_failed", stage, "report_issue"),
        InvalidName(_) => ("invalid_name", stage, "edit_manifest"),
        InvalidPath(_) => ("invalid_path", stage, "edit_manifest"),
        MissingOwner(_) => ("missing_owner", stage, "edit_manifest"),
        DuplicateOwner { .. } => ("duplicate_owner", stage, "edit_manifest"),
        UnknownItem(_) => ("unknown_item", stage, "check_item"),
        ExpectedCollection(_) => ("expected_collection", stage, "check_item"),
        ExpectedFile(_) => ("expected_file", stage, "check_item"),
        Metadata { source, .. } if source.kind() == io::ErrorKind::NotFound => {
            ("path_missing", "check", "check_path")
        }
        Metadata { .. } => ("metadata_failed", "check", "check_path"),
        NotDirectory(_) => ("not_directory", "check", "check_path"),
        NotFile(_) => ("not_file", "check", "check_path"),
        MissingRecord(_) => ("missing_record", "withdraw", "check_record"),
        RepeatedWithdrawal { first_step, .. } => {
            out["first_step"] = json!(first_step);
            ("repeated_withdrawal", "withdraw", "remove_duplicate")
        }
        Step { step, source, .. } => {
            out["step"] = json!(step);
            catalog_diagnostic(source, "withdraw", out)
        }
        Invariant(check) => {
            out["check"] = json!(check);
            ("verification_failed", "verify", "report_issue")
        }
    }
}

#[test]
fn debug_preserves_safe_facts_without_local_names_or_raw_sources() {
    use std::error::Error as _;
    let step = Error::Step {
        scope: "private scope".into(),
        step: 3,
        source: Box::new(Error::MissingRecord("private key".into())),
    };
    let failure = Failure::Read(io::Error::other("private path"));
    for message in [format!("{step:?}"), format!("{failure:?}")] {
        assert!(!message.contains("private"));
    }
    assert_eq!(
        failure
            .source()
            .unwrap()
            .downcast_ref::<io::Error>()
            .unwrap()
            .kind(),
        io::ErrorKind::Other
    );
    assert_eq!(Failure::Operation(step).diagnostic(None)["step"], 3);
}
