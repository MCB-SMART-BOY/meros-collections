# 变更记录

## 0.1.2

- 升级到 `meros 0.4.4`，锁定 `libmeros 0.1.1`，沿用现有 TOML 清单格式。
- 在[源码仓库](README.md#开发检查)新增 `cargo xtask` 开发检查和复验任务。`replay` 可用 `--bin` 指定已构建的程序，对照两棵 Git 树核对集合、收录路径和双向撤回。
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
