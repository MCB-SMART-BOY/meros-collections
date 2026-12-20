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
  check <根目录>               检查清单中的文件
  direct <集合>                查看直接成员
  reachable <集合>             展开所有可达集合和文件
  files <集合>                 只列可达文件
  parents <集合或文件>         反查直接所属集合
  records <集合>               查看每条收录记录及其成员
  owners <文件>                列出负责该文件的集合
  managed <集合>               列出该集合负责的文件
  withdraw <记录名> <新清单>   撤回一次收录，写入新文件";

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
            match (command.as_str(), rest) {
                ("check", []) => writeln!(output, "{}", catalog.check(Path::new(name))?)?,
                ("withdraw", [destination]) => {
                    let retained = catalog.withdraw(name)?;
                    let mut doc = text.parse::<toml_edit::DocumentMut>()?;
                    doc.get_mut("records")
                        .and_then(toml_edit::Item::as_table_like_mut)
                        .and_then(|records| records.remove(name))
                        .ok_or("missing record in manifest")?;
                    let mut file = File::create_new(destination)
                        .map_err(|error| format!("{destination}: {error}"))?;
                    file.write_all(doc.to_string().as_bytes())?;
                    writeln!(output, "withdrawn {name} direct={retained}")?;
                }
                ("withdraw", _) => return Err(USAGE.into()),
                (_, []) => {
                    for row in catalog.query(command, name)? {
                        writeln!(output, "{row}")?;
                    }
                }
                _ => return Err(USAGE.into()),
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
