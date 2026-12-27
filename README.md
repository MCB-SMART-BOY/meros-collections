# meros-collections

从一份 TOML 清单查出文件为什么会出现在交付材料里、由谁维护，以及撤回一条收录记录会少哪些文件。适合需要分别保留多种收录理由的项目。

如果只想列出 Git 跟踪的文件，用 `git ls-files` 即可。这里的集合由你在清单里声明。程序不扫描目录生成集合，也不修改文件权限。撤回只生成新清单，保留原清单和项目文件。

## 安装

使用最新稳定版 Rust 和 Cargo。

```sh
cargo +stable install meros-collections --version '=0.2.0' --locked
meros-collections --version
```

从 0.1.x 升级可继续使用原有清单。脚本可改用 [JSON 诊断](https://github.com/MCB-SMART-BOY/meros-collections/blob/v0.2.0/docs/diagnostics.md)，按原因和保存结果决定下一步。

## 撤下封面，入门页还在吗

资料包 `kit` 把 `start.md` 同时用作封面和欢迎页。包内还有一本手册 `book`，第一章也指向这份文件。编辑组 `editors` 负责维护它。

下面的命令在临时目录创建[这份样例](https://github.com/MCB-SMART-BOY/meros-collections/tree/v0.2.0/examples/handbook)。在同一个终端依次运行即可，无需克隆仓库。

```sh
demo=$(mktemp -d) && cd "$demo" || exit 1
printf '# 入门\n\n请先阅读常见问题。\n' > start.md
printf '# 常见问题\n\n入门页由编辑组维护。\n' > faq.md
cat > catalog.toml <<'TOML'
collections = ["kit", "book", "editors"]
files = ["start.md", "faq.md"]

[records]
cover = ["kit", "start.md"]
welcome = ["kit", "start.md"]
chapters = ["kit", "book"]
intro = ["book", "start.md"]
answers = ["book", "faq.md"]

[owners]
"start.md" = ["editors"]
TOML

meros-collections catalog.toml check .
meros-collections catalog.toml path kit start.md
meros-collections catalog.toml owners start.md
```

```text
ok collections=3 files=2 records=5 assignments=1
kit	cover	start.md
editors
```

`path` 给出一条最短收录路径。想知道还有哪些理由能保留这份文件，可以先在内存中依次撤回封面、欢迎页和整本手册。

```sh
meros-collections catalog.toml impact-check kit cover welcome chapters
```

```text
cover	unchanged
welcome	unchanged
chapters	lost	faq.md
chapters	lost	start.md
```

撤下封面和欢迎页，手册仍能带入 `start.md`。直到撤下手册，资料包才同时失去入门页和常见问题。预览没有写文件。

| 下一步 | 去哪里看 |
| --- | --- |
| 逐条撤回、查看剩余路径、恢复到上一步 | [手册实操](https://github.com/MCB-SMART-BOY/meros-collections/blob/v0.2.0/docs/walkthrough.md) |
| 编写清单、比较集合、查命令参数与输出 | [清单和命令参考](https://github.com/MCB-SMART-BOY/meros-collections/blob/v0.2.0/docs/reference.md) |
| 让脚本识别失败，确认新清单是否已保存 | [错误与恢复](https://github.com/MCB-SMART-BOY/meros-collections/blob/v0.2.0/docs/diagnostics.md) |
| 从源码构建、核对两版 Git 文件、复跑测试 | [开发与验收](https://github.com/MCB-SMART-BOY/meros-collections/blob/v0.2.0/docs/development.md) |
| 查看版本变化或取得源码和校验清单 | [变更记录](https://github.com/MCB-SMART-BOY/meros-collections/blob/v0.2.0/CHANGELOG.md) · [GitHub Release](https://github.com/MCB-SMART-BOY/meros-collections/releases/tag/v0.2.0) |

许可为 [MIT](https://github.com/MCB-SMART-BOY/meros-collections/blob/v0.2.0/LICENSE-MIT) 或 [Apache-2.0](https://github.com/MCB-SMART-BOY/meros-collections/blob/v0.2.0/LICENSE-APACHE)。
