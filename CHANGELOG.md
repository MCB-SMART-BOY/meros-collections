# 变更记录

## 0.2.0

- 新增可选的 `--diagnostic-format=json`。参数错误优先于读取清单，重名给出两个声明位置，撤回预览区分缺失和重复并报告失败步骤。
- 保留内部核对原因与底层错误来源。新清单已生成但回执输出失败时标明保存结果。
- 随包提供[手册示例](examples/handbook/catalog.toml)和[撤回与恢复教程](docs/walkthrough.md)。新增 `cargo xtask build` 和 `cargo xtask test`。
- 升级到 Meros 0.5.0、libmeros 0.2.0 和 meros-dag 0.2.0。沿用 0.1.x 的清单与成功输出。

## 0.1.3

- Rust 工具链跟随最新 stable。产品和开发工具共用一个 Cargo 工作区、一份锁文件和一组 lint 规则。`cargo xtask quick` 先检查整个工作区，再用真实 CLI 验证示例。打包和发布预演只选择产品包。
- 升级到 crates.io 的 `meros 0.4.6`，锁定 `libmeros 0.1.3` 和 `meros-dag 0.1.2`。兼容 0.1.0 至 0.1.2 的 TOML 清单和原有查询命令，安装后无需迁移。
- `impact-check` 在每次撤回后按清单独立重建，核对各条收录、直接成员、可达项、文件的可达父集合数、维护责任与实际失去的文件列表。`impact` 保留增量计算。
- `withdraw` 回读校验编辑后的 TOML，再在目标目录写完并同步临时文件，最后以拒绝覆盖的方式生成新清单。修复写入失败可能留下不完整新目标的问题。
- `cargo xtask replay` 在两版 Git 文件集合中加入循环引用，并对真实路径验证重复收录、两种撤回顺序、逐步落盘回读和维护责任。保留 `--bin` 和原有标准输出格式。

## 0.1.2

- 升级到 `meros 0.4.4`，锁定 `libmeros 0.1.1`，沿用现有 TOML 清单格式。
- 在[源码仓库](docs/development.md)新增 `cargo xtask` 开发检查和复验任务。`replay` 可用 `--bin` 指定已构建的程序，对照两棵 Git 树核对集合、收录路径和双向撤回。
- [升级前的对照](https://github.com/MCB-SMART-BOY/meros/blob/bbc271bbaad9d87133750f2835d3a5167dcec700/docs/engineering/verification.md#candidates)固定 0.1.1 的产品源码，两组依赖各通过 10 项测试，跳过 1 项计时测试。用 Meros `v0.4.2` 和 `v0.4.3` 复验时，两组的标准输出逐字节相同。

## 0.1.1

- 用 Meros 0.4.3 的 `Model` 声明对象与关系，沿用现有 TOML 格式。
- 新增 `union`、`intersection` 和 `difference`，可选择直接成员或递归展开的文件。
- 用 `path` 查询一条有具体收录记录的最短路径，支持平行记录、自引用和循环。
- 用 `impact` 在内存中依次撤回记录并列出刚失去的文件。`impact-check` 还会在每次撤回后完整展开核对。

## 0.1.0

- 使用 TOML 清单组织项目文件，查询直接成员、递归可达对象和文件所属的集合。允许集合互相引用。
- 为每次收录保留独立记录，可按记录名撤回并写出新清单。
- 单独查询文件由哪些集合负责，以及每个集合负责哪些文件。提供本仓库清单和文件存在性检查。
