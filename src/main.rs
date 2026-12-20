mod catalog;

use std::env;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use catalog::Catalog;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const USAGE: &str = "\
meros-collections <清单.toml> <命令> <参数>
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
  impact-check <集合> <记录名>...       同上，每步对照完整重算
  withdraw <记录名> <新清单>            撤回一次收录，写入新文件

meros-collections catalog.toml intersection direct docs release
meros-collections catalog.toml impact release quick-start front-page manuals";

fn run() -> Result<()> {
    let args = env::args_os()
        .skip(1)
        .map(|arg| arg.into_string().map_err(|_| "expected UTF-8 arguments"))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut output = io::stdout().lock();
    match args.as_slice() {
        [option] if option == "-h" || option == "--help" => writeln!(output, "{USAGE}")?,
        [option] if option == "--version" => {
            writeln!(output, "meros-collections {}", env!("CARGO_PKG_VERSION"))?
        }
        [path, command, name, rest @ ..] => {
            let text = fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
            let mut catalog = Catalog::parse(&text).map_err(|error| format!("{path}: {error}"))?;
            let rows = match (command.as_str(), rest) {
                ("check", []) => vec![catalog.check(Path::new(name))?],
                ("path", [target]) => catalog.path(name, target)?,
                ("union" | "intersection" | "difference", [a, b]) => {
                    catalog.combine(command, name, a, b)?
                }
                ("impact" | "impact-check", [_, ..]) => {
                    catalog.impact(name, rest, command == "impact-check")?
                }
                ("withdraw", [destination]) => {
                    let retained = catalog.withdraw(name)?.retained;
                    let mut doc = text.parse::<toml_edit::DocumentMut>()?;
                    doc.get_mut("records")
                        .and_then(toml_edit::Item::as_table_like_mut)
                        .and_then(|records| records.remove(name))
                        .ok_or("missing record in manifest")?;
                    let mut file = File::create_new(destination)
                        .map_err(|error| format!("{destination}: {error}"))?;
                    file.write_all(doc.to_string().as_bytes())?;
                    vec![format!("withdrawn {name} direct={retained}")]
                }
                (
                    "direct" | "reachable" | "files" | "parents" | "records" | "owners" | "managed",
                    [],
                ) => catalog.query(command, name)?,
                _ => return Err(USAGE.into()),
            };
            for row in rows {
                writeln!(output, "{row}")?;
            }
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("meros-collections: {error}");
            ExitCode::FAILURE
        }
    }
}
