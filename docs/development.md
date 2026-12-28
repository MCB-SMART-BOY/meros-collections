# 从源码构建和参与开发

只使用命令行工具时，从[安装和预览](../README.md#先预览再决定)开始。下面的命令用于构建、排查问题或修改代码。

## 选择入口

| 你手中有什么 | 可以做什么 |
| --- | --- |
| `cargo install` 安装的程序 | 在自己的目录运行查询和撤回。用 `meros-collections --version` 核对版本 |
| 解压的 `.crate` | 在含 `Cargo.toml` 的目录用 `cargo +stable test --locked` 跑产品测试。包含[手册样例](../examples/handbook/catalog.toml)，不含 xtask |
| 完整源码压缩包 | 解压后进入含 `.cargo` 和 `xtask` 的根目录，可构建并跑工作区检查。Git 历史不在压缩包里 |
| Git 检出 | 除上述操作，还能[回放两个提交](verification.md#用两个版本复核)和修改代码。浅克隆可能缺少标签 |

[0.2.0 正式发行](https://github.com/MCB-SMART-BOY/meros-collections/releases/tag/v0.2.0)提供产品包、完整源码压缩包和校验清单。发行包保留发布当时的文档，主分支的指南可能有更新。核对同一版本用 [`v0.2.0` 标签](https://github.com/MCB-SMART-BOY/meros-collections/tree/v0.2.0)。如何验证下载见[验收指南](verification.md#核对下载文件)。

## 第一次构建

在一个空目录中用 Git 取得默认分支的源码。如果已经拿到完整源码，请跳过这一段，直接进入根目录。

```sh
git clone https://github.com/MCB-SMART-BOY/meros-collections.git &&
cd meros-collections
```

使用 rustup 管理的最新 Rust stable，需有 rustfmt 和 Clippy。工作区包含产品与不发布的开发工具 xtask，共用[依赖配置](../Cargo.toml)和[锁文件](../Cargo.lock)。依赖从 crates.io 获取，无需另行检出 Meros。

```sh
cargo +stable xtask build
cargo +stable run --quiet --locked -- examples/handbook/catalog.toml check examples/handbook
cargo +stable xtask ci
```

中间一条在源码根目录检查随包手册，应输出 `ok collections=3 files=2 records=5 assignments=1`。最后一条覆盖格式、Clippy、工作区测试、仓库清单和合成数据回放，退出码应为 0。需要四个外部仓库的[计时测试](performance.md)默认跳过。

## 做一次小改动

假设你打算改进撤回时的错误提示。先把失败缩成一份没有私有文件名的最小清单，记录原清单、目标状态和预期退出码。在 [CLI 测试](../tests/cli.rs)或[诊断测试](../tests/diagnostics.rs)中复现，再根据问题定位修改。

| 读者观察到的现象 | 从哪里查起 |
| --- | --- |
| 命令解析或文件写入与回执不符 | [命令入口](../src/main.rs) |
| 原因正确，诊断码或建议操作不对 | [本地错误](../src/error.rs)及 [JSON 诊断](../src/diagnostic.rs) |
| 预览少报或多报了文件 | [增量计算](../src/catalog/impact.rs)与[独立对照](../src/catalog/impact/reference.rs) |

在源码根目录运行 `cargo +stable xtask test` 看用例结果，再用 `cargo +stable xtask quick` 检查整份修改。改示例时也要从空目录连跑到恢复步骤。向 [GitHub Issues](https://github.com/MCB-SMART-BOY/meros-collections/issues) 报告一般问题，或提交改动时，请附版本、合成输入、预期和实际结果。公开前移除私人路径、清单和原始日志。

## 常用任务

下表接在 `cargo +stable xtask` 后面。运行 `help` 查看完整参数。

| 任务 | 适用场景 |
| --- | --- |
| `build`、`test` | 按锁文件构建产品、测试整个工作区 |
| `smoke` | 用 CLI 检查仓库清单、直接交集和撤回预览 |
| `quick` | 检查格式、Clippy 和测试，再运行 `smoke` 及三组回放 |
| `ci` | 先用 `cargo metadata --locked --format-version 1` 解析全部依赖，再运行 `quick` |
| `replay`、`bench` | 分别用于[回放 Git 树](verification.md)和[比较算法开销](performance.md) |
| `package`、`release-check` | [检查产品包和预演发布](verification.md#查看候选包) |

[首页](../README.md) · [版本变化](../CHANGELOG.md) · [为什么保留多条记录](membership.md)
