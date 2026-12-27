mod replay;

use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const HELP: &str = "\
cargo xtask <任务>
  build          按锁文件构建 meros-collections
  test           测试工作区（包括打包样例的 CLI 步骤）
  quick          检查工作区格式、Clippy、测试，再跑 smoke 和重放样例
  smoke          检查 catalog.toml、直接交集和撤回影响
  ci             完整解析工作区锁定依赖，再运行 quick
  package        在注册表依赖可用时打包并验证 meros-collections
  release-check  在干净工作树运行 ci、package 并预演发布 meros-collections
  replay --repo <路径> --before <版本> --after <版本> [--bin <文件>]
                 对照 Git 树复验集合、环、重复收录、撤回与维护责任
  bench          复跑四仓库计时，需设置 MEROS_PROJECTS
  help           显示本页";

const PRODUCT: &str = "meros-collections";

fn workspace() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives inside the workspace")
}

fn cargo_command() -> Command {
    let mut command = Command::new(env!("CARGO"));
    command.current_dir(workspace());
    command
}

fn cargo(args: &[&str]) -> Result<()> {
    eprintln!("+ cargo {}", args.join(" "));
    let status = cargo_command().args(args).status()?;
    if !status.success() {
        return Err(format!("cargo {} failed ({status})", args[0]).into());
    }
    Ok(())
}

fn stdout(command: &mut Command) -> Result<String> {
    let out = command
        .stderr(Stdio::inherit())
        .output()
        .map_err(|error| format!("{command:?}: {error}"))?;
    if !out.status.success() {
        return Err(format!("{command:?} failed ({})", out.status).into());
    }
    Ok(String::from_utf8(out.stdout)?)
}

enum Cli {
    Cargo,
    Binary(PathBuf),
}

impl Cli {
    fn parse(options: &[&str]) -> Result<Self> {
        match options {
            [] => Ok(Self::Cargo),
            ["--bin", file] => {
                let path = std::path::absolute(file)?;
                if !path.is_file() {
                    return Err(format!("--bin is not a file: {file}").into());
                }
                Ok(Self::Binary(path))
            }
            _ => Err(HELP.into()),
        }
    }

    fn check(
        &self,
        file: &Path,
        args: &[&str],
        expected: impl IntoIterator<Item = impl AsRef<str>>,
    ) -> Result<()> {
        let mut command = match self {
            Self::Binary(binary) => {
                let mut command = Command::new(binary);
                command.env_clear();
                command
            }
            Self::Cargo => {
                let mut command = cargo_command();
                command.args(["run", "--quiet", "--locked", "--package", PRODUCT, "--"]);
                command
            }
        };
        let output = stdout(command.arg(file).args(args))?;
        check_rows(args, &output, expected)
    }
}

fn check_rows(
    args: &[&str],
    output: &str,
    expected: impl IntoIterator<Item = impl AsRef<str>>,
) -> Result<()> {
    let mut rows = output.split_inclusive('\n');
    for (i, row) in expected.into_iter().enumerate() {
        let want = format!("{}\n", row.as_ref());
        let got = rows.next();
        if got != Some(want.as_str()) {
            return Err(format!("{args:?} line {}: expected {want:?}, got {got:?}", i + 1).into());
        }
    }
    if let Some(extra) = rows.next() {
        return Err(format!("{args:?}: unexpected row {extra:?}").into());
    }
    Ok(())
}

fn smoke() -> Result<()> {
    let cli = Cli::Cargo;
    let file = Path::new("catalog.toml");
    cli.check(
        file,
        &["check", "."],
        ["ok collections=4 files=6 records=10 assignments=5"],
    )?;
    cli.check(
        file,
        &["intersection", "direct", "docs", "release"],
        ["file README.md"],
    )?;
    let steps = [
        "impact-check",
        "release",
        "quick-start",
        "front-page",
        "manuals",
    ];
    cli.check(
        file,
        &steps,
        [
            "quick-start\tunchanged",
            "front-page\tunchanged",
            "manuals\tlost\tCHANGELOG.md",
            "manuals\tlost\tREADME.md",
        ],
    )?;
    println!("catalog.toml: check, intersection and impact-check passed");
    Ok(())
}

fn test_workspace() -> Result<()> {
    cargo(&["test", "--workspace", "--locked"])
}

fn quick() -> Result<()> {
    cargo(&["fmt", "--all", "--check"])?;
    cargo(&[
        "clippy",
        "--workspace",
        "--locked",
        "--all-targets",
        "--",
        "-D",
        "warnings",
    ])?;
    test_workspace()?;
    smoke()?;
    // Exercise the real CLI after Cargo finishes testing this workspace.
    eprintln!("+ replay synthetic trees (quoted paths, one-sided and empty inputs)");
    replay::check_fixtures(&Cli::Cargo)
}

fn ci() -> Result<()> {
    // Resolve the entire locked dependency graph before running the checks.
    eprintln!("+ cargo metadata --locked --format-version 1");
    let status = cargo_command()
        .args(["metadata", "--locked", "--format-version", "1"])
        .stdout(Stdio::null())
        .status()?;
    if !status.success() {
        return Err(format!("cargo metadata failed ({status})").into());
    }
    quick()
}

fn package() -> Result<()> {
    cargo(&["package", "--locked", "--package", PRODUCT])
}

fn run(args: &[&str]) -> Result<()> {
    match args {
        [] | ["help" | "-h" | "--help"] => println!("{HELP}"),
        ["build"] => cargo(&["build", "--locked", "--package", PRODUCT])?,
        ["test"] => test_workspace()?,
        ["smoke"] => smoke()?,
        ["quick"] => quick()?,
        ["ci"] => ci()?,
        ["package"] => package()?,
        ["release-check"] => {
            let status = ["status", "--porcelain", "--untracked-files=normal"];
            if !stdout(Command::new("git").current_dir(workspace()).args(status))?.is_empty() {
                return Err("release-check requires a clean working tree".into());
            }
            ci()?;
            package()?;
            cargo(&["publish", "--dry-run", "--locked", "--package", PRODUCT])?;
        }
        [
            "replay",
            "--repo",
            repo,
            "--before",
            before,
            "--after",
            after,
            options @ ..,
        ] => replay::run(&Cli::parse(options)?, repo, before, after)?,
        ["bench"] => {
            env::var_os("MEROS_PROJECTS")
                .ok_or("set MEROS_PROJECTS to the parent directory of the four repositories")?;
            cargo(&[
                "test",
                "--release",
                "--locked",
                "--package",
                PRODUCT,
                "--bin",
                PRODUCT,
                "measure_coverage",
                "--",
                "--ignored",
                "--nocapture",
            ])?;
        }
        _ => return Err(HELP.into()),
    }
    Ok(())
}

fn main() -> ExitCode {
    let args = env::args().skip(1).collect::<Vec<_>>();
    if let Err(error) = run(&args.iter().map(String::as_str).collect::<Vec<_>>()) {
        eprintln!("xtask: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binary_is_relative_to_the_caller() -> Result<()> {
        assert!(matches!(Cli::parse(&[])?, Cli::Cargo));
        let Cli::Binary(path) = Cli::parse(&["--bin", "Cargo.toml"])? else {
            panic!("expected direct command");
        };
        assert_eq!(path, env::current_dir()?.join("Cargo.toml"));
        assert!(Cli::parse(&["--bin"]).is_err());
        assert!(Cli::parse(&["--bin", "."]).is_err());
        assert!(Cli::parse(&["--bin", "a", "--bin", "b"]).is_err());
        Ok(())
    }

    #[test]
    fn check_output_including_final_line_ending() -> Result<()> {
        check_rows(&[], "a\nb\n", ["a", "b"])?;
        for invalid in ["a\nb", "a\r\nb\r\n", "a\n", "b\na\n", "a\nb\n\n"] {
            assert!(check_rows(&[], invalid, ["a", "b"]).is_err());
        }
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn direct_command_uses_clean_environment_and_checks_status() -> Result<()> {
        let cli = Cli::parse(&["--bin", "/bin/sh"])?;
        cli.check(
            Path::new("-c"),
            &["test -z \"$CARGO_MANIFEST_DIR\" && echo ok"],
            ["ok"],
        )?;
        assert!(
            cli.check(Path::new("-c"), &["echo ok; exit 7"], ["ok"])
                .is_err()
        );
        Ok(())
    }
}
