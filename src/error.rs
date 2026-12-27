//! Catalog failures. Names and underlying errors are local context only.
use meros::{BindError, MerosError};
use serde::Serialize;
use std::{fmt, io, path::PathBuf};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Collection,
    File,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Position {
    pub kind: Kind,
    pub index: usize,
}

impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let array = match self.kind {
            Kind::Collection => "collections",
            Kind::File => "files",
        };
        write!(f, "{array}[{}]", self.index)
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Check {
    ManifestRecord,
    DocumentRecord,
    EditedManifest,
    ItemName,
    RecordName,
    Inclusion,
    ReachableFile,
    NestedScope,
    CoverageScope,
    ReferenceRecord,
    LostFiles,
    FileBinding,
    DeclaredFiles,
    RecordCount,
    UnexpectedRecord,
    Endpoints,
    Owners,
    ReferenceScope,
    ReferenceRoot,
    DirectMembers,
    Reachable,
    CoverageSize,
    ReachableScope,
    NestedCoverage,
    ParentCount,
}

#[derive(thiserror::Error)]
pub enum Error {
    #[error("命令或参数有误，请用 --help 查看用法")]
    Usage,
    #[error("清单格式或字段有误，请核对 TOML 及收录记录的两项参数")]
    Parse(#[from] toml_edit::de::Error),
    #[error("无法编辑清单，请核对 TOML 格式")]
    Edit(#[from] toml_edit::TomlError),
    #[error("{duplicate} 与 {first} 重名，请改名或删除重复声明")]
    DuplicateItem {
        first: Position,
        duplicate: Position,
        source: BindError,
    },
    #[error("内部对象绑定冲突，请检查程序版本")]
    Binding(#[from] BindError),
    #[error("核对 {role} 关系失败，请保留原清单并报告问题")]
    StrictEdge {
        role: &'static str,
        source: meros::StrictEdgeError,
    },
    #[error("关系存储操作失败，请检查程序版本")]
    Store(#[from] MerosError),
    #[error("名称 {0:?} 无效，请检查空白或控制字符")]
    InvalidName(String),
    #[error("文件路径 {0:?} 无效，请使用相对路径")]
    InvalidPath(String),
    #[error("请为 {0:?} 指定负责集合或移除此项")]
    MissingOwner(String),
    #[error("文件 {file:?} 的负责集合 {owner:?} 重复，请移除重复项")]
    DuplicateOwner { file: String, owner: String },
    #[error("找不到 {0:?}，请核对集合或文件声明")]
    UnknownItem(String),
    #[error("{0:?} 是文件，请改用集合名")]
    ExpectedCollection(String),
    #[error("{0:?} 是集合，请改用文件名")]
    ExpectedFile(String),
    #[error("无法检查 {path:?}，请核对路径和读取权限")]
    Metadata { path: PathBuf, source: io::Error },
    #[error("{0:?} 不是目录，请核对根目录")]
    NotDirectory(PathBuf),
    #[error("{0:?} 不是普通文件，请核对清单路径")]
    NotFile(PathBuf),
    #[error("找不到记录 {0:?}，请核对清单中的记录名")]
    MissingRecord(String),
    #[error("记录 {key:?} 已在第 {first_step} 步撤回，请删除重复参数")]
    RepeatedWithdrawal { key: String, first_step: usize },
    #[error("集合 {scope:?} 第 {step} 步撤回失败，{source}")]
    Step {
        scope: String,
        step: usize,
        source: Box<Error>,
    },
    #[error("内部核对失败（{0:?}），请保留原清单并报告问题")]
    Invariant(Check),
}
