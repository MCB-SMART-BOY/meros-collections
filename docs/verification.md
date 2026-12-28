# 怎样确认撤回和打包结果

## 自己的清单

要知道一次撤回会少哪些文件，先用 `impact`。操作涉及多层引用、平行记录或环时，可以用同样的参数执行 `impact-check`。它会在开始前及每一步之后从剩余清单重建关系，再核对结果。两个命令都只在内存中预览。

在[首页的小清单](../README.md#先预览再决定)所在目录执行。即使做完了[三次撤回](walkthrough.md)，原来的 `catalog.toml` 也还在。

```sh
meros-collections catalog.toml impact-check kit cover welcome chapters
```

```text
cover	unchanged
welcome	unchanged
chapters	lost	start.md
```

应与首页逐行相同。预览只说明指定起点的可达文件如何变化。真正写出新清单后，仍要对新文件运行 `records`、`files` 和 `check`。如果收到 `collections.verification_failed`，保留原清单和诊断的 `check` 字段，按[错误与恢复](diagnostics.md)排查。

[独立对照](../src/catalog/impact/reference.rs)按记录名和端点计算预期值，不依赖 Store 或增量缓存提供答案。核对项包括收录与维护关系、直接成员、可达项、文件的可达父集合数和每步失去的文件。覆盖计算总是包括起点，`reachable` 只在有回路时列出起点。

[预览测试](../src/catalog/impact.rs)对三条记录枚举 8 种声明组合及 120 个长度为 1 到 4 的撤回序列，两种预览共 1,920 例。另一组将 12 条记录轮换撤回，每步从删去相应记录的 TOML 重建 Store，12 组共 144 步。[CLI 用例](../tests/cli.rs)还覆盖三条记录的六种排列、回读、重复收录和维护责任。

## 用两个版本复核

这一步需要切换到带有历史和标签的[源码检出](development.md#选择入口)。在 meros-collections 仓库根目录运行。

```sh
cargo +stable xtask replay --repo . --before v0.1.3 --after v0.2.0
```

标准输出首行应为

```text
before=20 after=30 shared=20 unchanged=8 changed=12 added=10 removed=0 union=30
```

两版共有 20 个同名路径，其中 8 个内容未变，12 个内容变化。后续各行列出新增和删除的路径以及变化前后的 blob ID。只统计 Git blob，包含符号链接，跳过子模块。只改模式不算内容变化，改名按删除和新增处理。路径需符合[清单规则](reference.md#清单)。

`replay` 用 `git ls-tree` 读取两次提交，不切换当前分支。它把两版文件分别建成子集合，让每个版本与它的文件集合互相引用。核对直接交集、可达文件的交集、并集、双向差集和收录路径，再按两种顺序撤回版本，检查断开的环会不会错误地留住文件。并集非空时还给同一路径加两条直接收录和两项责任，逐步写出新清单并回读。

要比较两个程序，在命令末尾加 `--bin <可执行文件>`，相对路径从调用目录解析。子进程清空继承的环境变量。省略 `--bin` 时通过 `cargo run --locked` 运行本项目。固定同一对输入版本，分别确认退出码为 0 后再逐字节比较标准输出。提交号和诊断会写到标准错误。

### 跨仓对照

若本地另有 Meros 仓库，且含下列两个版本，可从 meros-collections 根目录复跑一次旧数据。按实际路径替换 `$HOME/Projects/meros`。普通构建和测试不要求该仓库。

```sh
cargo +stable xtask replay --repo "$HOME/Projects/meros" --before v0.4.5 --after 20e9817d89e85a62a034b450446519b811e494ad
```

标准输出首行应为

```text
before=443 after=491 shared=443 unchanged=362 changed=81 added=48 removed=0 union=491
```

[更早的跨仓验证](https://github.com/MCB-SMART-BOY/meros-collections/blob/v0.1.3/README.md#在两个-git-版本之间复验集合与撤回)记录了两组依赖对同一份 0.1.1 源码的对照，以及从 Meros 的 430 个跟踪文件建立 15 个集合并核对覆盖范围的实验。这些数字用于解释旧实验，不能用来判断当前仓库应该有几个文件。

## 核对下载文件

从 [0.2.0 发行页](https://github.com/MCB-SMART-BOY/meros-collections/releases/tag/v0.2.0)下载名字以 `meros-collections-0.2.0` 开头的三份附件。放在同一个新目录，进入该目录后使用 GNU coreutils 的 `sha256sum`。

```sh
sha256sum -c meros-collections-0.2.0-SHA256SUMS
```

`-source.tar.gz` 和 `.crate` 应各报告一次成功。两包解压后的顶层目录同名，请分开解压。下面在各自的子目录内完成检查，命令结束后仍在下载目录。请在新目录执行，任一步失败就停下。

```sh
mkdir source product &&
tar -xzf meros-collections-0.2.0-source.tar.gz -C source &&
tar -xzf meros-collections-0.2.0.crate -C product &&
(cd source/meros-collections-0.2.0 && cargo +stable xtask ci) &&
(cd product/meros-collections-0.2.0 && cargo +stable test --locked)
```

两次检查均应成功，四仓[计时](performance.md)默认跳过。产品包只测产品，完整源码还会测试开发工具。

## 查看候选包

回到**干净的 Git 检出**根目录。下面的检查针对本地候选，可能与已发行的版本包含不同文档。

```sh
cargo +stable package --locked --package meros-collections --list
cargo +stable xtask package
```

检查列表是否有 `README.md`、`docs/` 中的各页、`examples/handbook/` 下的三个文件、测试和许可证。包内容由 [Cargo.toml](../Cargo.toml) 的 `include` 决定。[仓内清单的 release 集合](reference.md#例子里的集合和真实软件包)只是一种收录示例。

对待发行的新版本用 `cargo +stable xtask release-check` 运行 `ci`、`package` 和 `cargo publish --dry-run --locked`。这会访问注册表，检查通过后也不会上传。核对既有版本请使用上面的公开附件。

[首页](../README.md) · [开发与贡献](development.md) · [性能取舍](performance.md)
