# 从源码构建与验收

初次使用请先看[安装和样例](../README.md)。下面的开发任务需要完整源码，包括 `.cargo` 和 `xtask`。可以使用 Git 检出，也可以下载 [GitHub Release](https://github.com/MCB-SMART-BOY/meros-collections/releases/tag/v0.2.0) 中的 `meros-collections-0.2.0-source.tar.gz`。crates.io 的 `.crate` 包只包含产品、测试、样例与相应文档。

## 常用任务

在仓库根目录运行。[工具链配置](https://github.com/MCB-SMART-BOY/meros-collections/blob/v0.2.0/rust-toolchain.toml) 跟随最新 Rust stable，使用 rustfmt 和 Clippy。产品与不发布的 [xtask](https://github.com/MCB-SMART-BOY/meros-collections/blob/v0.2.0/xtask/Cargo.toml) 共享 [Cargo 工作区](../Cargo.toml)、Rust 2024 edition、lint 和 [锁文件](../Cargo.lock)。产品依赖 crates.io 的 `meros 0.5.0`，锁文件还记录了 `libmeros 0.2.0` 和 `meros-dag 0.2.0`，构建时无需检出其他仓库。

```sh
cargo +stable xtask build
cargo +stable run --locked -- examples/handbook/catalog.toml check examples/handbook
cargo +stable xtask ci
```

| `cargo +stable xtask` 任务 | 用途 |
| --- | --- |
| `build` | 按锁文件构建产品 |
| `test` | 整个工作区测试，包含[手册实操](walkthrough.md)的两种选择与新清单回读 |
| `smoke` | 用真实 CLI 检查仓库清单、直接交集和撤回影响 |
| `quick` | 检查格式、Clippy 和测试，运行 `smoke`，重放带引号路径、单侧为空和两边都为空的样例 |
| `ci` | 先用 `cargo metadata --locked --format-version 1` 解析所有传递依赖，再运行 `quick` |
| `package` | 用 `cargo package --locked` 打包并验证产品 |
| `release-check` | 在干净 Git 工作树运行 `ci`、`package` 和 `cargo publish --dry-run --locked`，不上传 |
| `help` | 查看参数和其余任务 |

### 核对发布文件

维护者可以在发布前用以下命令列出实际收录的文件，检查示例、测试及许可证。用 `release-check` 验收待发布版本，正式上传由维护者单独执行。

```sh
cargo +stable package --locked --package meros-collections --list
cargo +stable xtask release-check
```

要核对下载内容，把源码、`.crate` 和 `SHA256SUMS` 三份附件放在同一目录，在装有 GNU coreutils 的系统上运行 `sha256sum -c meros-collections-0.2.0-SHA256SUMS`。解压源码后可在根目录重跑 `cargo +stable xtask ci`。解压 `.crate` 后可在其中运行 `cargo +stable test --locked` 来验收用户拿到的产品包。

## 对照两个 Git 版本

在带有历史记录的源码检出中，选两次提交。例如对比本仓库的两次发行。

```sh
cargo +stable xtask replay --repo . --before v0.1.2 --after v0.1.3
```

`replay` 用 `git ls-tree` 读取两版文件，不切换当前分支。每个版本各建一个子集合，与自己的文件集合互相引用。工具核对直接交集、可达文件的交集、并集、双向差集和收录路径，再按两种顺序撤回版本，核对环断开后失去的文件。并集非空时还为一个路径设置两条直接收录与两项责任，逐步撤回、写出并用 CLI 回读。

第一行列出两版文件数、共享数、内容不变和变化的数量、新增、删除与并集大小。后续列出增删路径和变化的 blob ID。包含符号链接，跳过子模块。只改文件模式不算内容变化，改名按删除和新增处理。文件名须为符合清单规则的 UTF-8 字符串。

追加 `--bin <程序文件>` 可测试已构建的 CLI，路径从运行命令的目录解析。子进程清空继承的环境变量。省略该选项时通过 `cargo run --locked` 运行本仓库产品。对照两个程序时，固定两版 Git 提交，分别确认成功后逐字节比较标准输出。提交号和诊断走标准错误。

## 如何核对撤回结果

[清单实现](../src/catalog.rs) 每次运行用 Meros 的 `Model` 创建内存 Store，按名称重建集合和文件。`catalog.inclusion` 保留每条收录的身份，同一对端点在集合中只计一次。`catalog.management` 单独保存维护责任。比较集合使用 `ScopeView`，查最短路径按收录记录做广度优先搜索。

撤回在 `ObjectMap::commit` 中协调记录名和 Store 事务，最后一条同端点记录消失时移除直接成员。事务只覆盖内存操作，写出新文件与输出回执是独立步骤。遇到中断时按[保存结果](diagnostics.md)处理。

[增量计算](../src/catalog/impact.rs) 记录每个文件被多少个可达集合直接收录。集合之间的边断开时重新遍历集合，再检查刚失去的集合中的文件。`impact-check` 额外使用[独立对照](../src/catalog/impact/reference.rs)，按剩余记录名和端点重建关系，计算预期结果时不读取 Store 或增量缓存。核对项包括直接成员、可达范围、文件的可达父集合数、维护责任和每步刚失去的文件。覆盖计算包括起点，`reachable` 仅在有回路时列出起点。

测试以三条独立记录的 8 种声明组合和 120 个撤回序列检查两种预览，共 1,920 例。另对 12 条记录轮换撤回顺序，每步用删去记录的 TOML 重新构建 Store。共 144 步，核对文件差集与责任。CLI 测试还覆盖仓库清单中三条记录的全部六种排列。

## 单独复跑计时

[计时测试](../src/catalog/impact/measure.rs) 使用四份 Git 历史快照，普通测试默认跳过。将 `MEROS_PROJECTS` 设为这些仓库的共同父目录。

| 子目录 | 需要的标签 |
| --- | --- |
| `meros` | `v0.4.2` |
| `mcbtodo` | `v0.7.2` |
| `meros-repo-index` | `v0.2.1` |
| `meros-collections` | `v0.1.0` |

```sh
MEROS_PROJECTS="$HOME/Projects" cargo +stable xtask bench
```

用 `git ls-tree` 读取路径，比较撤回一个文件、连续撤回文件和移除整个子集合的成本。四个纳秒数依次是增量初始化、增量更新、首次完整展开、逐步完整重算。计时不包含清单解析和 `impact-check` 的额外核对。测试会对比两种算法逐步失去的文件。不要从一次测试推断所有数据上的速度。

[首页](../README.md) · [清单和命令](reference.md) · [版本变化](../CHANGELOG.md)
