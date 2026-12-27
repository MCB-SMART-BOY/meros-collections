# meros-collections

用一份 TOML 清单管理项目文件。可以查发布包会带上哪些文件、哪些集合直接收录了某个文件、谁负责维护它。撤回一条收录记录后，还能查到同一文件通过哪些集合留在发布包里。

下例按团队的交付计划组织文件。实际发布的 crate 内容由 [Cargo.toml](Cargo.toml) 中的 `include` 决定。

当前源码为 0.2.0 开发版，尚未发布。沿用 0.1.x 的 TOML 清单、成功输出与排序规则。脚本可以选用[单行 JSON 诊断](#脚本如何处理失败)，请按字段决定下一步。

## 先试本仓库的清单

使用最新稳定版 Rust。将三份相互匹配的 Git 源码并排检出为同一父目录下的 `libmeros/`（main，0.2.0）、`meros/`（master，0.5.0）和 `meros-collections/`（main，0.2.0）。下列命令从父目录运行。只检出本仓或使用旧版邻仓时，Cargo 会拒绝解析。请确认两个上游的工作版本已就绪。

```sh
cd meros-collections
cargo +stable metadata --locked --format-version 1 > /dev/null
cargo +stable build --locked
export PATH="$PWD/target/debug:$PATH"
meros-collections catalog.toml check .
```

如果设置了 `CARGO_TARGET_DIR`，请将上述可执行文件目录改为该目录下的 `debug/`。也可以用 `cargo +stable run --locked -- catalog.toml check .` 执行命令。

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

### 比较清单中的两个集合

同一对集合可以比较一层成员，也可以比较最终发布的文件。把下表中的参数放在 `meros-collections catalog.toml` 之后。

| 参数 | 示例结果 |
| --- | --- |
| `union direct release docs` | 三个子集合和三个文件，README 只出现一次 |
| `intersection direct release docs` | 只有 `file README.md` |
| `difference direct release docs` | 两个子集合 `docs`、`licenses` 和文件 `Cargo.toml` |
| `intersection files release docs` | 上面的五个可达文件，两边可以相互到达 |
| `difference files release licenses` | `CHANGELOG.md`、`Cargo.toml` 和 `README.md` |

`direct` 保留对象种类。`files` 从两边分别递归展开，去掉集合后才比较。差集按左边减右边计算。多个记录指向同一成员时，集合运算仍然只算一个成员。

### 文件是通过哪条路径进来的

```sh
meros-collections catalog.toml path docs LICENSE-MIT
```

```text
docs	downloads	release
release	terms	licenses
licenses	mit	LICENSE-MIT
```

每行依次给出来源集合、收录记录名和成员，用制表符分隔。`path` 按经过的收录次数找一条最短路径。步数相同时，按沿途记录名序列的字典序选择。查询起点自身时，至少需要一条边。查不到时输出为空。给文件登记维护责任不会产生收录路径。

### 谁收录、谁负责

| 命令 | 结果 |
| --- | --- |
| `meros-collections catalog.toml parents README.md` | `docs` 和 `release` 直接收录了它 |
| `meros-collections catalog.toml owners README.md` | `docs` 和 `maintainers` 负责维护它 |
| `meros-collections catalog.toml managed maintainers` | `Cargo.toml`、`README.md`、`src/main.rs` |
| `meros-collections catalog.toml direct maintainers` | 输出为空，该集合没有直接成员 |
| `meros-collections catalog.toml parents LICENSE-MIT` | 只有 `licenses`，即使 `release` 递归可达该文件 |

### 撤回两条直接记录和最后一条间接路径

下图只画出与 README 有关的收录路径和维护责任。实线标出收录记录名，虚线表示维护责任。

```mermaid
flowchart LR
    release -->|quick-start| readme[README.md]
    release -->|front-page| readme
    release -->|manuals| docs
    docs -->|downloads| release
    docs -->|overview| readme
    docs -. 维护 .-> readme
    maintainers -. 维护 .-> readme
```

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

`records` 的两列用制表符分隔。同一份 README 分别用作项目首页和快速入门，有两个独立的记录名。以下命令依次撤回快速入门、首页和指向文档集合的收录。三个输出文件名都必须尚不存在。

```sh
meros-collections catalog.toml withdraw quick-start one.toml
meros-collections one.toml withdraw front-page two.toml
meros-collections two.toml path release README.md
meros-collections two.toml withdraw manuals three.toml
meros-collections three.toml files release
meros-collections three.toml parents README.md
meros-collections three.toml owners README.md
```

| 撤回的记录 | 回执 | 从 `release` 到 README 的剩余路径 | 本步失去的文件 |
| --- | --- | --- | --- |
| `quick-start` | `direct=true` | `front-page` 和经 `docs` 的路径 | 无 |
| `front-page` | `direct=false` | `manuals` → `docs` → `overview` | 无 |
| `manuals` | `direct=false` | 无 | `CHANGELOG.md` 和 `README.md` |

回执的 `direct` 表示刚撤回的那对端点之间是否还有收录记录。第三步撤回的是 `release` 对 `docs` 的收录。`release` 可达的文件只剩 `Cargo.toml` 和两份许可证。README 仍是 `docs` 的直接成员，负责人仍为 `docs` 和 `maintainers`。每一步都保留前一份清单和项目文件。

### 在撤回前预览影响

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

程序只读一次清单，按命令行的顺序在内存中逐条撤回。每步仅列出从上一步到当前这一步刚失去的文件。`unchanged` 指可达文件集合保持不变，直接成员和最短路径仍可能改变。上例直到移除 `manuals` 才失去 README。

将命令改成 `impact-check` 可在撤回前和每一步之后，按清单中的记录名与端点独立重建集合关系。它核对直接成员、递归可达项、每个文件的可达父集合数、维护责任和逐步失去的文件列表。覆盖计算始终包含起点本身，`reachable` 只在有回路时列出起点。记录不存在、重复撤回或核对失败时，命令以错误退出并且不输出部分结果。两个命令都不会写入清单。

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
- 列表按输出行排序。路径按步输出，影响预览按撤回顺序输出，每步内按路径排序。没有匹配项时标准输出为空。清单无效、引用不存在、文件检查失败或命令参数错误时，程序在标准错误中说明原因并返回 1。`withdraw` 只创建新文件，拒绝覆盖已有路径。

## 脚本如何处理失败

默认错误提示面向本机操作者，可能含有本地名称。将 `--diagnostic-format=json` 放在清单路径前或清单路径与命令之间，失败时标准错误输出一行 JSON，退出码为 1。程序先检查命令、参数数量和集合运算模式，再读取清单。查询和预览只在全部成功后写标准输出。

```sh
meros-collections --diagnostic-format=json catalog.toml impact-check release quick-start quick-start
```

```json
{"action":"remove_duplicate","code":"collections.repeated_withdrawal","command":"impact-check","first_step":1,"stage":"withdraw","step":2}
```

`code` 标识原因，`stage` 标识阶段，`action` 给出处理建议。诊断只列已识别的命令和必要位置，不传入路径、原始参数、对象编号、清单内容或底层错误文本。

| 原因 | 处理 |
| --- | --- |
| `collections.usage` | 核对命令、参数数量及模式。即使清单缺失或含重名，也先处理参数错误 |
| `collections.invalid_manifest` | 检查 TOML 语法及字段。若有 `byte_offset`，它是解析器报告的起始字节偏移量，从 0 开始 |
| `collections.duplicate_item` | 查看 `first` 和 `duplicate`。每个位置含 `kind`（`collection` 或 `file`）及各自数组从 0 开始的 `index`，按先集合再文件的声明顺序定位 |
| `collections.missing_record` | 核对记录名。预览中的 `step` 从 1 开始，标明首个失败步骤 |
| `collections.repeated_withdrawal` | 保留 `first_step` 指向的首次撤回，移除 `step` 指向的重复参数 |
| `collections.relation_table_failed` 或 `collections.relation_failed` | 核对时无法启动整表检查，或读取具体关系失败。`role` 区分收录记录 `records` 与维护责任 `owners`，内部对象编号不传出 |
| `collections.verification_failed` | 查看 `check`，保留原清单并报告核对差异 |
| `collections.destination_exists` | 已有目标保持不变，请指定新文件名 |
| `collections.save_failed` | `outcome=unknown`，先核查目标路径和内容，勿自动重复撤回 |
| `collections.receipt_failed` | `outcome=saved`，新清单已保存，回执未能完整输出。读取目标文件，勿重复撤回 |

暂存写入失败或目标已存在时，`outcome=not_saved`。如果清理暂存文件也报错，同一行会额外给出 `warning=collections.cleanup_failed`，保留主错误及保存结果。输出管道在传输中断开时，已送出的字节无法撤回。

## 实现与验证

[目录实现](src/catalog.rs) 通过工作区中的相对路径和版本依赖同级的 `meros 0.5.0`。[Cargo.lock](Cargo.lock) 还包含其使用的 `libmeros 0.2.0` 和 `meros-dag 0.2.0`。每次运行用一份 `Model` 声明文件类型、收录和维护关系，创建内存 Store 后按清单重建。文件是数据对象，集合是 Scope。`ObjectMap` 将清单中的名称映射到本次运行的对象编号。跨运行使用文件路径、集合名和记录名定位业务对象。

集合运算直接复用 Meros 的 `ScopeView`，不会创建临时集合对象。路径搜索按收录关系广度优先遍历，每个集合最多展开一次。

`catalog.inclusion` 的每条关系保留独立身份，同一对端点在 Scope 中只有一个直接成员。撤回时，`ObjectMap::commit` 协调记录名与 Store 事务，移除指定关系，并在最后一条同端点记录消失时移除直接成员。事务只覆盖内存变更，写出新清单是单独的文件操作。`catalog.management` 单独保存维护责任。直接反查使用 `Query::scopes_containing`，递归查询使用 `Store::reachable`。

`withdraw` 先在内存中编辑 TOML，重新解析并确认只移除了指定记录。随后通过 `tempfile` 在目标目录暂存并同步内容，使用 `persist_noclobber` 写到新名称。写入失败时不会把半份清单放到目标路径。若其他进程先创建了同名文件，命令会返回错误并保留已有文件。目标目录必须可写。文件系统需要支持在重命名时拒绝覆盖已有路径，或支持硬链接。进程被强制终止可能留下临时文件，此机制也不保证断电后目录项持久化。

### 开发检查

在源码仓库根目录运行以下命令。[rust-toolchain.toml](rust-toolchain.toml) 跟随 Rust 的 `stable` 通道，包含 rustfmt 和 Clippy。用 `rustup update stable` 更新本机稳定通道。CI 安装当前稳定工具链，执行相同的检查。

根 [Cargo.toml](Cargo.toml) 定义一个工作区。默认成员是产品 `meros-collections`，开发工具 [xtask](xtask/Cargo.toml) 只用 Rust 标准库，不发布。两者共享 Rust 2024 edition、许可、仓库地址、lint 设置和根锁文件。`cargo run --locked -- catalog.toml check .` 仍直接运行产品。`cargo test --workspace --locked` 同时运行两个包的测试。

```sh
cargo xtask help
cargo xtask quick
cargo xtask ci
```

- `quick` 检查主包和开发工具的格式、Clippy（所有目标，警告视为错误）及测试，测试结束后再用实际程序执行 `smoke` 和三组重放样例，覆盖带引号的路径、单边为空和两边都为空的输入。有未提交改动时也可运行。单独执行 `cargo xtask smoke` 可核对示例清单的文件、直接交集与撤回影响。
- 普通 CI 在同级目录检出这三个仓库并执行 `cargo +stable xtask ci`。它先执行完整的 `cargo metadata --locked --format-version 1`，再运行 `quick`。只查看直接依赖会漏掉缺失的传递依赖。锁文件不固定相邻 Git 仓库的提交，复验时需同时记录三份提交号。
- 发布验收独立运行。版本标签 CI 执行 `cargo +stable xtask package`，对产品包做完整的 `cargo package --locked` 校验。打包时 Cargo 按版本解析注册表依赖。应先发布 `libmeros 0.2.0` 和 `meros-dag 0.2.0`，再发布 `meros 0.5.0`。本地源码可用时，尚未发布的上游仍会阻断打包。
- `cargo +stable xtask release-check` 要求工作树干净，依次运行 `ci`、`package` 和 `cargo publish --dry-run --locked --package meros-collections`，不会上传。

### 在两个 Git 版本之间复验集合与撤回

指定一个本地仓库和两个可解析到提交的版本。以下示例从相邻的 Meros 仓库读取 `v0.4.5` 和 [0.4.6 发行包记录的源码提交](https://github.com/MCB-SMART-BOY/meros/commit/20e9817d89e85a62a034b450446519b811e494ad)。请先确认本地仓库含有这两个版本。

```sh
cargo xtask replay --repo ../meros --before v0.4.5 --after 20e9817d89e85a62a034b450446519b811e494ad
```

`replay` 用 `git ls-tree` 读取两版文件，在临时目录把每一版建成独立子集合，用当前 CLI 核对直接交集、可达文件的交集、并集和双向差集。每个非空版本抽查一条收录路径，优先选内容发生变化的共享路径。每版的集合与其文件集合互相引用。按两种顺序逐一撤回两个版本，将 `impact` 和 `impact-check` 分别与 Git 路径差集核对，确认断开的环不会保留文件。

并集非空时，再为一个真实路径添加两条直接记录和两个维护者，经版本集合保留间接路径。先撤直接记录和先撤间接路径两种顺序都要通过预览核对。另按第一种顺序逐步写出三份新清单，每次回读核对记录、直接成员、全部可达文件和双向维护查询。验证清单仅用于模拟收录和责任，Git 提供路径及内容标识。整个过程不切换检出版本，任何一项不符都会返回失败。

上述示例的首行应为

```text
before=443 after=491 shared=443 unchanged=362 changed=81 added=48 removed=0 union=491
```

首行列出两版文件数、共享路径数、内容不变和变化的数量、新增、删除及并集大小。后续按行列出增删路径和同路径内容变化的两版 blob ID。只统计 Git blob，包含符号链接，跳过子模块。只改文件模式不算内容变化，改名按删除和新增处理。路径必须是符合本清单规则的 UTF-8 字符串。比较多个仓库时逐仓调用这条命令即可。

如需对比两份已构建的程序，给 `replay` 追加 `--bin <文件>`。相对路径从调用目录解析。命令清空产品子进程继承的环境变量，直接执行指定文件，找不到文件或执行失败时返回错误。省略 `--bin` 时仍通过 `cargo run --locked` 运行当前项目。下例采用默认构建目录。若设置了 `CARGO_TARGET_DIR`，请将 `--bin` 指向该目录中的实际程序。

```sh
cargo build --locked
cargo xtask replay --repo ../meros --before v0.4.5 --after 20e9817d89e85a62a034b450446519b811e494ad \
  --bin target/debug/meros-collections
```

对同一对提交分别运行基线和候选程序，先确认两次命令都成功，再逐字节比较标准输出。每次运行都会先按 Git 路径核对产品输出的每一行及换行符，随后打印上述统计和路径明细。提交号和诊断写到标准错误，临时目录和程序路径不会出现在标准输出中。

历史对照中，[Meros 的候选版本检查](https://github.com/MCB-SMART-BOY/meros/blob/bbc271bbaad9d87133750f2835d3a5167dcec700/docs/engineering/verification.md#candidates)用同一份 `meros-collections 0.1.1` 源码做了两次构建。基线使用锁定的 `meros 0.4.3` 和 `libmeros 0.1.0`，候选使用本地的 `meros 0.4.4` 和 `libmeros 0.1.1`。两次构建各通过 5 项单元测试和 5 项 CLI 测试，均跳过 1 项计时测试。

以 Meros `v0.4.2` 和 `v0.4.3` 为输入，文件数从 434 增至 437。共享路径中 411 个内容不变、23 个内容变化，另有 3 个新增路径，没有删除。两次构建都通过集合、收录路径和双向撤回核对，`replay` 的标准输出逐字节相同。

### 在另一个仓库里核对覆盖范围

用 [Meros v0.4.1](https://github.com/MCB-SMART-BOY/meros/tree/v0.4.1) 的 430 个 Git 跟踪文件做了第二次对照。按顶层目录划分集合，在测试清单中另加仓库集合、两组负责人、两条指向 README 的直接收录，以及仓库与文档集合之间的回路。文件来自真实检出，归属和回路是试验设置。

15 个集合、445 条收录和两项维护责任下，分别从仓库和文档集合执行 `files`，结果都与排序后的 Git 文件清单逐行一致。撤回仓库对 README 的两条直接收录后，文件仍可经文档集合到达，两个负责人都保留。用自己的清单复核时，可以比较以下两个输出。这里假设清单中的 `repo` 集合覆盖整个仓库，文件名不含换行。

```sh
out=$(mktemp -d) || exit 1
git -c core.quotePath=false ls-files | LC_ALL=C sort > "$out/expected"
meros-collections catalog.toml files repo > "$out/listed"
diff -u "$out/expected" "$out/listed"
```

### 哪些撤回值得增量计算

[影响计算](src/catalog/impact.rs) 只服务于同一清单、同一起点下的连续撤回。它记录可达集合之间的边，以及每个文件被多少个可达集合直接收录。撤回同一对端点的最后一条记录才会改变直接成员。文件变更只更新相应计数。子集合断开时重新遍历集合间的边，再检查刚失去的集合中的文件。这样，即使一组集合内部互相引用，失去从起点进入这组集合的最后一条路径后也会被正确移除。

[独立对照](src/catalog/impact/reference.rs) 从剩余清单按名称重建直接成员和可达范围，计算预期结果时不读取 Meros Store 或增量缓存。普通 `impact` 跳过这项额外工作。

三条独立记录的真值表遍历 8 种声明组合和 120 个长度为 1 至 4 的撤回序列，分别检查两种预览，共 1,920 例。用声明位和首次使用位置判断首错或成功输出。另对 12 条记录轮换撤回顺序。每个顺序都从原清单开始，每一步从删去对应记录的 TOML 重新构建 Store。12 组共 144 步，增量结果与重建后的文件差集逐步一致，文件维护责任也保留。CLI 测试还覆盖上面三条记录的全部六种排列，逐次写出、回读和比对原件。另一个测试交换集合和文件在清单中的顺序，让本地编号发生变化，按名称查询仍得到同一路径和负责人。

另一组计时使用四个 Git 标签的 1,404 个文件。Meros v0.4.2、mcbtodo v0.7.2、meros-repo-index v0.2.1 和 meros-collections v0.1.0 各自组成一个子集合，`release` 收录四者。`docs` 收录四份 README，与 `release` 相互引用，也引用自身。`release` 另有两条收录 Meros README 的记录。共 8 个集合、1,417 条收录、两项独立维护责任。收录和责任都由试验设置。

| 从 release 撤回 | 失去文件 | 增量计算 | 每步完整展开并取差集 |
| --- | ---: | ---: | ---: |
| Meros 排在第一位的文件 | 1 | 6.8 µs | 133.8 µs |
| 逐条撤回 Meros 按 Git 路径排序的前 256 个文件 | 255 | 0.318 ms | 27.927 ms |
| 一次移除 mcbtodo 子集合 | 944 | 77.7 µs | 62.5 µs |

[早期计时](https://github.com/MCB-SMART-BOY/meros-collections/tree/v0.1.2)在 Linux ARM64 上用 release 构建交替运行两种实现，分别预热一次后取 15 次的中位数。表中时间包括事务撤回及每步计算失去的文件编号，排除清单解析、初始覆盖构建和终端输出。初始构建增量状态约需 84–87 µs，首次完整展开文件约需 115–117 µs。完整计算每步使用 `Store::reachable` 提取文件并与前一步做差集，在计时结束后，两个独立的 Store 分别将编号转回文件路径，再逐步比对每次失去的文件。0.1.3 的 `impact-check` 还会按原清单独立重建，计时测试不包含该额外检查。

连续撤回少量文件适合复用覆盖状态。一次移除较大的子集合时，增量路径需要逐项扣除原有计数，本例中完整展开剩余成员更快。上述数字只反映本次数据和环境。

要复跑[这组计时](src/catalog/impact/measure.rs)，请将 `MEROS_PROJECTS` 设为四个本地 Git 仓库的父目录。子目录名需与仓库名一致，每个仓库应含上文对应的标签。测试直接用 `git ls-tree` 读取文件清单，不会切换工作分支。每行的四个纳秒数依次表示增量初始化、增量更新、首次完整展开和逐步完整重算。

```sh
MEROS_PROJECTS="$HOME/Projects" cargo xtask bench
```

## 许可证

[MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE)
