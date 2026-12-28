# 只撤下入门页，保留常见问题

手册有 `start.md` 和 `faq.md` 两章。编辑组准备修订入门页，希望本期资料包暂时只带常见问题，仍由编辑组维护入门页。先确认允许修改哪些集合，再挑要撤回的记录。

## 准备独立副本

使用[首页安装的命令](../README.md#先预览再决定)。下面创建一个新目录，首页的小清单原样保留。如果创建或进入临时目录失败，请先停下检查目录权限。已下载[随包样例](../examples/handbook/catalog.toml)的读者也可以把 `examples/handbook/` 里的三个文件复制到空目录，在该目录直接从[核对范围](#核对范围)开始。

```sh
guide=$(mktemp -d) && cd "$guide" &&
printf '# 入门\n\n请先阅读常见问题。\n' > start.md &&
printf '# 常见问题\n\n入门页由编辑组维护。\n' > faq.md &&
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
```

## 核对范围

```sh
meros-collections catalog.toml check .
meros-collections catalog.toml parents start.md
meros-collections catalog.toml owners start.md
meros-collections catalog.toml impact kit cover welcome chapters
```

```text
ok collections=3 files=2 records=5 assignments=1
book
kit
editors
cover	unchanged
welcome	unchanged
chapters	lost	faq.md
chapters	lost	start.md
```

手册和资料包都直接收录入门页，编辑组维护它。**撤下 `chapters` 会把常见问题一起带走。** 先只撤下资料包里的两个直接用途。每次写入都指定新文件名。任何一步失败时先[检查保存结果](diagnostics.md#如何处理写入失败)。

```sh
meros-collections catalog.toml withdraw cover one.toml
meros-collections one.toml withdraw welcome two.toml
meros-collections two.toml path kit start.md
```

```text
withdrawn cover direct=true
withdrawn welcome direct=false
kit	chapters	book
book	intro	start.md
```

## 预览只撤下入门页的影响

从剩余路径中选 `intro`。这条记录属于手册，撤回它也会影响手册本身。每次预览只报告一个起点看到的变化，分别核对两边。

```sh
meros-collections two.toml impact-check kit intro
meros-collections two.toml impact-check book intro
```

```text
intro	lost	start.md
intro	lost	start.md
```

如果手册须保持完整，到这里先停下。可以另做一份 `two.toml` 副本，在 `[records]` 下添加 `faq_only = ["kit", "faq.md"]`，重新预览 `chapters`。这样资料包可以脱离手册，单独保留常见问题。

## 允许同时修改手册时

确认其他引用手册的集合也能接受这个变化，再从未改动的 `two.toml` 生成审核稿。

```sh
meros-collections two.toml withdraw intro review.toml
meros-collections review.toml check .
meros-collections review.toml files kit
meros-collections review.toml files book
meros-collections review.toml owners start.md
```

```text
withdrawn intro direct=false
ok collections=3 files=2 records=2 assignments=1
faq.md
faq.md
editors
```

两行 `faq.md` 分别来自资料包和手册。两边都只剩常见问题，编辑组仍负责入门页，原文件也还在。用 `diff -u catalog.toml review.toml` 应看到 `cover`、`welcome`、`intro` 三条记录消失。`diff` 发现差异时返回 1。

如果审核没有通过，改用 `two.toml` 保留手册中的入门页，或选用 `catalog.toml` 恢复全部用途。

```sh
meros-collections two.toml files kit
meros-collections catalog.toml records kit
```

```text
faq.md
start.md
chapters	book
cover	start.md
welcome	start.md
```

[处理已有目标文件](diagnostics.md#目标已存在时怎么办) · [自己写清单](reference.md#清单) · [回到首页](../README.md)
