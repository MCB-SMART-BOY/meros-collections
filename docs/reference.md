# 清单和命令参考

适用于 `meros-collections 0.2.0`。可用 `--version` 核对安装。第一次使用请先看[只读预览](../README.md#先预览再决定)。

```text
meros-collections [--diagnostic-format=json] <清单.toml> <命令> <参数>
meros-collections --help
meros-collections --version
```

所有参数使用 UTF-8。清单、`check` 的根目录和 `withdraw` 的输出路径都从调用时的工作目录解析。其余命令用清单中的名称查询，即使文件不在本机也能运行。

## 清单

以下 Bash 命令在新的临时目录写入 `my.toml`。给含点号的 TOML 键加引号，以免它被解读为多层键。

```sh
work=$(mktemp -d) && cd "$work" &&
cat > my.toml <<'TOML' &&
collections = ["kit", "editors"]
files = ["start.md"]

[records]
cover = ["kit", "start.md"]

[owners]
"start.md" = ["editors"]
TOML
meros-collections my.toml files kit &&
meros-collections my.toml owners start.md
```

```text
start.md
editors
```

这两次查询只读清单。要验证项目文件是否存在，用 `check` 指定它们所在的根目录，见[缺少文件的例子](walkthrough.md#清单有这份文件磁盘上有吗)。

| 字段 | 规则 |
| --- | --- |
| `collections` | 必填字符串数组。每个集合名只声明一次 |
| `files` | 必填字符串数组。文件名与集合名共用一个命名空间。写相对路径，用 `/` 分隔，禁止空路径段、`.`、`..`、反斜杠和冒号 |
| `[records]` | 可选。每个记录名唯一，值恰好是 `[来源集合, 已声明的集合或文件]`。允许同一对端点有多条记录，允许自引用和循环 |
| `[owners]` | 可选。键为已声明文件，值为一个或多个负责集合，不能重复。没有负责人时省略这一项。责任不会随收录传递 |

文件名、集合名和记录名均不能为空，不能含控制字符或首尾空白。根级不接受额外字段。每次运行都从清单重建关系。两条记录即使指向同一对端点，也能按不同的记录名分别撤回。

## 命令

下表的用法接在清单路径之后。`集合`、`文件`、`记录` 都指清单中的名称，`项` 可以是集合或文件。

| 用法 | 成功时的输出 |
| --- | --- |
| `check <根目录>` | 检查根目录和**所有声明文件**，包括未收录的文件。输出集合数、文件数、记录数、文件与负责人配对数 |
| `direct <集合>` | 一层成员，每行 `collection 名称` 或 `file 路径` |
| `reachable <集合>` | 沿收录递归可达的成员，格式同 `direct`。有回路时会列出起点 |
| `files <集合>` | 全部可达文件，每行一个路径 |
| `parents <项>` | 直接收录该项的集合 |
| `records <集合>` | 每条直接记录一行，两列为记录名、成员名 |
| `owners <文件>` | 负责该文件的集合 |
| `managed <集合>` | 该集合负责的文件 |
| `union <模式> <A> <B>` | A 或 B 包含的成员 |
| `intersection <模式> <A> <B>` | A 和 B 都包含的成员 |
| `difference <模式> <A> <B>` | A 包含而 B 没有的成员 |
| `path <集合> <项>` | 一条最短收录路径，每步三列为来源集合、记录名、成员名 |
| `impact <集合> <记录>…` | 依次在内存中撤回一条或多条记录，每步列出该集合刚失去的文件 |
| `impact-check <集合> <记录>…` | 同上。开始前和每步后还根据清单独立重建并核对结果 |
| `withdraw <记录> <新清单>` | 创建一份删除该条收录的新清单。输出 `withdrawn 记录名 direct=true` 或 `direct=false`，表示同一对端点是否仍有直接记录 |

`check` 按系统规则跟随符号链接，目标可能在根目录外。只检查是否为普通文件，不读文件内容。使用自己信任的根目录和清单。

集合运算的模式只能是 `direct` 或 `files`。前者保留一层成员及其类型，后者先分别展开两边的可达文件，再比较路径。集合成员去重。`records` 会逐条保留收录理由。

列表按行排序。`records`、`path` 和两种预览的列用制表符分隔。`path` 按步输出，等长时选记录名序列按字典序最小的路径。到起点自身也需要至少一次收录。预览按参数顺序输出，每步按路径排序，每行是 `记录名`、`lost`、`文件名`，没有失去文件时仅两列 `记录名`、`unchanged`。

没有匹配项时查询成功，标准输出为空。查找未声明的名称会失败。成功退出码为 0，错误为 1，详见[错误与恢复](diagnostics.md)。

## 例子里的集合和真实软件包

这是一份独立示例。打开另一个终端，进入[完整源码或解包的 crate](development.md#选择入口)根目录，确认能看到仓库自带的 [catalog.toml](../catalog.toml)。这里的 `docs` 和 `release` 互相引用。先用已安装的 CLI 验证首页的结论在这份清单里是否也成立。

```sh
meros-collections catalog.toml impact release quick-start front-page terms manuals
```

```text
quick-start	unchanged
front-page	unchanged
terms	lost	LICENSE-APACHE
terms	lost	LICENSE-MIT
manuals	lost	CHANGELOG.md
manuals	lost	README.md
```

撤回 `quick-start` 后还有 `front-page`。这两条直接记录都撤回后，`release` 还能沿 `manuals` 到达 `docs`，再沿 `overview` 找到 README。撤回 `terms` 只影响许可证，撤回 `manuals` 才会失去 README 和变更记录。

原清单仍保留全部记录。留在同一目录，对照直接交集、展开后的差集、收录路径和文件维护责任。

```sh
meros-collections catalog.toml intersection direct docs release
meros-collections catalog.toml difference files release licenses
meros-collections catalog.toml path docs LICENSE-MIT
meros-collections catalog.toml managed maintainers
```

```text
file README.md
CHANGELOG.md
Cargo.toml
README.md
docs	downloads	release
release	terms	licenses
licenses	mit	LICENSE-MIT
Cargo.toml
README.md
src/main.rs
```

第一行是直接交集，接下来三行是文件差集。三行带记录名的路径说明 `docs` 如何找到许可证，最后三行是维护清单。`src/main.rs` 由 `maintainers` 维护，未收录在示例的 `release` 集合中。实际发布的 crate 按 [Cargo.toml](../Cargo.toml) 的 `include` 打包，包含 `src/main.rs`。

[逐步撤回](walkthrough.md) · [保留指定文件](handbook.md) · [开发与验收](development.md) · [首页](../README.md)
