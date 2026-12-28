# meros-collections

`meros-collections` 是一个命令行工具，用 TOML 清单追踪文件被收录的理由，预览撤回记录后资料包会少哪些文件。

文件列表里只有一行 `start.md`，看不出它有几种用途。它既是资料包的封面，也是欢迎页，包内的手册还引用了它。撤下封面和欢迎页，入门页还在吗？

集合和收录理由由你维护。工具不扫描目录，也不制作压缩包。如果只想列出 Git 跟踪的文件，`git ls-files` 就够了。

## 先预览，再决定

在有 rustup 和最新稳定版 Rust 的环境中安装 [0.2.0](https://crates.io/crates/meros-collections/0.2.0)。以下命令使用 Bash，在同一终端依次运行，无需克隆仓库。

```sh
cargo +stable install meros-collections --version '=0.2.0' --locked
```

在临时目录写一份清单。`kit` 是资料包，`book` 是手册。`impact` 只读清单，暂时不用创建 `start.md`。

```sh
demo=$(mktemp -d) && cd "$demo" &&
cat > catalog.toml <<'TOML' &&
collections = ["kit", "book"]
files = ["start.md"]

[records]
cover = ["kit", "start.md"]
welcome = ["kit", "start.md"]
chapters = ["kit", "book"]
intro = ["book", "start.md"]
TOML
meros-collections catalog.toml impact kit cover welcome chapters
```

```text
cover	unchanged
welcome	unchanged
chapters	lost	start.md
```

- 撤掉 `cover` 和 `welcome` 后，手册仍收录入门页，资料包没有少文件。
- 再撤掉 `chapters`，资料包失去整本手册，`start.md` 这才从包中消失。

预览没有改写清单。看到上面三行结果后，留在临时目录[实际撤回、查剩余路径、恢复到上一步](docs/walkthrough.md)。`withdraw` 只生成新清单，原件和项目文件都保留。

- [只撤下入门页，保留常见问题](docs/handbook.md) · [为什么同一文件要有多条记录](docs/membership.md)
- [自己写清单、查命令](docs/reference.md) · [脚本报错后判断是否已保存](docs/diagnostics.md)
- [构建和参与开发](docs/development.md) · [验证结果](docs/verification.md) · [性能取舍](docs/performance.md)

[版本变化](CHANGELOG.md) · [正式发行](https://github.com/MCB-SMART-BOY/meros-collections/releases/tag/v0.2.0) · [MIT](LICENSE-MIT) 或 [Apache-2.0](LICENSE-APACHE)
