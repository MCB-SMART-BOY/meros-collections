# meros-collections

用一份 TOML 清单管理项目文件。可以查发布包会带上哪些文件、哪些集合直接收录了某个文件、谁负责维护它。撤回一条收录记录后，还能查到同一文件通过哪些集合留在发布包里。

下例按团队的交付计划组织文件。实际发布的 crate 内容由 [Cargo.toml](Cargo.toml) 中的 `include` 决定。

## 先试本仓库的清单

安装稳定版 Rust、Cargo 和 Git。在空目录运行以下命令。

```sh
cargo install meros-collections --version 0.1.0 --locked
git clone --depth 1 --branch v0.1.0 https://github.com/MCB-SMART-BOY/meros-collections.git
cd meros-collections
meros-collections catalog.toml check .
```

[示例清单](catalog.toml) 登记了这个仓库中的六个文件。`check .` 以当前目录为根，逐个确认它们存在且为普通文件。

```text
ok collections=4 files=6 records=10 assignments=5
```

### 发布包里有哪些文件

```sh
meros-collections catalog.toml direct release
```

```text
collection docs
collection licenses
file Cargo.toml
file README.md
```

`release` 直接收录两个集合和两个文件。要把子集合包含的文件一起列出，运行以下命令。

```sh
meros-collections catalog.toml files release
```

```text
CHANGELOG.md
Cargo.toml
LICENSE-APACHE
LICENSE-MIT
README.md
```

`docs` 又引用了 `release`。用 `reachable release` 能看到这条回路上的起点 `collection release`，每个可达项只出现一次。`files` 只输出其中的文件路径，每行一条。清单中还有一份 `src/main.rs`，它只登记了维护责任，未被发布包收录。

### 谁收录、谁负责

| 命令 | 结果 |
| --- | --- |
| `meros-collections catalog.toml parents README.md` | `docs` 和 `release` 直接收录了它 |
| `meros-collections catalog.toml owners README.md` | `docs` 和 `maintainers` 负责维护它 |
| `meros-collections catalog.toml managed maintainers` | `Cargo.toml`、`README.md`、`src/main.rs` |
| `meros-collections catalog.toml direct maintainers` | 输出为空，该集合没有直接成员 |
| `meros-collections catalog.toml parents LICENSE-MIT` | 只有 `licenses`，即使 `release` 递归可达该文件 |

### 撤回两次收录

```sh
meros-collections catalog.toml records release
```

```text
front-page	README.md
manifest	Cargo.toml
manuals	docs
quick-start	README.md
terms	licenses
```

`records` 的两列用制表符分隔。同一份 README 分别用作项目首页和快速入门，有两个独立的记录名。先撤回快速入门，再撤回首页。以下命令需要两个尚不存在的文件名。

```sh
meros-collections catalog.toml withdraw quick-start one.toml
meros-collections one.toml withdraw front-page two.toml
meros-collections two.toml parents README.md
meros-collections two.toml files release
```

第一步输出 `withdrawn quick-start direct=true`，因为首页仍然收录了 README。第二步输出 `withdrawn front-page direct=false`。此时直接收录 README 的集合只剩 `docs`。`release` 仍可通过 `docs` 找到它，所以最后一条命令输出的五个文件保持不变。两次撤回都保留原清单、项目文件和维护责任。

## 编写自己的清单

```toml
collections = ["release", "writers"]
files = ["README.md"]

[records]
intro = ["release", "README.md"]

[owners]
"README.md" = ["writers"]
```

- `collections` 和 `files` 为必填数组。集合名和文件名共用一个命名空间，必须唯一。名称和记录名不能为空，不能含控制字符或首尾空白。
- 文件名使用相对路径，目录用 `/` 分隔。禁止空路径段、`.`、`..`、反斜杠和冒号。`check <根目录>` 按系统规则跟随符号链接，只检查文件类型。其他命令仅依据清单查询，不访问所列文件。
- 可选的 `[records]` 每行用一个唯一的记录名指向一对已声明的对象，第一项为集合，第二项为文件或集合。允许多条记录指向同一对对象，允许自引用和相互引用。
- 可选的 `[owners]` 按文件列出一个或多个负责集合，同一集合名不能重复。没有负责集合的文件直接省略这一行。责任仅供查询，不沿集合传递，也不更改文件权限。
- 查询按输出行排序。没有匹配项时标准输出为空。清单无效、引用不存在、文件检查失败或命令参数错误时，程序在标准错误中说明原因并返回 1。`withdraw` 只创建新文件，拒绝覆盖已有路径。

## 实现与验证

[目录实现](src/catalog.rs) 使用 [Meros](https://github.com/MCB-SMART-BOY/meros) 0.4.2。每次运行从清单建立内存 Store。文件是数据对象，集合是 Scope。`ObjectMap` 将清单中的名称映射到本次运行的对象编号。跨运行使用记录名定位收录。

`catalog.inclusion` 的每条关系保留独立身份，同一对端点在 Scope 中只有一个直接成员。撤回时，`ObjectMap::commit` 协调记录名与 Store 事务，移除指定关系，并在最后一条同端点记录消失时移除直接成员。事务只覆盖内存变更，写出新清单是单独的文件操作。`catalog.management` 单独保存维护责任。直接反查使用 `Query::scopes_containing`，递归查询使用 `Store::reachable`。

在源码根目录运行以下命令。测试覆盖关系身份、循环、自引用、无效引用、文件检查、撤回后重新加载和拒绝覆盖。

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo run --locked -- catalog.toml check .
```

### 在另一个仓库里核对覆盖范围

用 [Meros v0.4.1](https://github.com/MCB-SMART-BOY/meros/tree/v0.4.1) 的 430 个 Git 跟踪文件做了第二次对照。按顶层目录划分集合，在测试清单中另加仓库集合、两组负责人、两条指向 README 的直接收录，以及仓库与文档集合之间的回路。文件来自真实检出，归属和回路是试验设置。

15 个集合、445 条收录和两项维护责任下，分别从仓库和文档集合执行 `files`，结果都与排序后的 Git 文件清单逐行一致。撤回仓库对 README 的两条直接收录后，文件仍可经文档集合到达，两个负责人都保留。用自己的清单复核时，可以比较以下两个输出。这里假设清单中的 `repo` 集合覆盖整个仓库，文件名不含换行。

```sh
out=$(mktemp -d) || exit 1
git -c core.quotePath=false ls-files | LC_ALL=C sort > "$out/expected"
meros-collections catalog.toml files repo > "$out/listed"
diff -u "$out/expected" "$out/listed"
```

## 许可证

[MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE)
