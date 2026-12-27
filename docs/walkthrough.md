# 把入门页从资料包中撤下

目标是让 `kit` 暂时不再包含 `start.md`，同时保留 `faq.md` 和编辑组的维护责任。先看看哪一次撤回会影响其他文件，再决定改哪一条记录。

## 准备清单

已运行 [README 的样例](../README.md) 时，留在刚才的临时目录即可。已下载源码时，也可以在源码根目录把[随包手册](../examples/handbook/catalog.toml)复制到一个新目录。以下步骤使用已安装的 `meros-collections`。

```sh
demo=$(mktemp -d) || exit 1
cp examples/handbook/* "$demo/" && cd "$demo" || exit 1
```

## 查清现状

```sh
meros-collections catalog.toml check .
meros-collections catalog.toml files kit
meros-collections catalog.toml parents start.md
meros-collections catalog.toml records kit
```

`files kit` 列出 `faq.md` 和 `start.md`。`parents start.md` 列出 `book` 和 `kit`。最后一条命令按记录名列出资料包的每次直接收录。

```text
chapters	book
cover	start.md
welcome	start.md
```

同一文件有两个直接用途。还有一条路经过手册。

```text
kit  ── cover ────────────────────► start.md
     ├─ welcome ──────────────────► start.md
     └─ chapters ──► book ── intro ──► start.md
                          └─ answers ► faq.md
```

## 先撤回两条直接记录

```sh
meros-collections catalog.toml impact-check kit cover welcome
meros-collections catalog.toml withdraw cover one.toml
meros-collections one.toml withdraw welcome two.toml
meros-collections two.toml path kit start.md
```

```text
cover	unchanged
welcome	unchanged
withdrawn cover direct=true
withdrawn welcome direct=false
kit	chapters	book
book	intro	start.md
```

两步预览均显示 `unchanged`，可达文件都还在。第一步的 `direct=true` 表示 `welcome` 仍把同一文件直接放在 `kit` 中。第二步的 `direct=false` 表示这对端点间已没有记录。此时 `path` 显示，经 `book` 仍能到达入门页。

每次 `withdraw` 只撤回一条记录。要接着上一步操作，把刚生成的新清单当作输入。目标文件名必须尚不存在。任何一步失败时先停下，按[错误与恢复](diagnostics.md)检查保存结果。

## 从同一份清单预览两个选择

```sh
meros-collections two.toml impact-check kit chapters
meros-collections two.toml impact-check kit intro
```

```text
chapters	lost	faq.md
chapters	lost	start.md
intro	lost	start.md
```

撤回 `chapters` 会移出整本手册。撤回 `intro` 只会移出入门页，但手册自身和其他引用手册的集合也会受影响。`impact-check kit` 只报告从 `kit` 看到的变化。如果还要保留完整的手册，可在清单副本中给 `kit` 单独收录 `faq.md`，复核后再撤回 `chapters`。

这里假定编辑组同意一起更新手册。选择 `intro`，生成供审核的新清单。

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

`check` 仍然找到两个文件。`start.md` 留在磁盘上，仍由 `editors` 负责。你可以用 `diff -u catalog.toml review.toml` 复核删去的三条记录。`diff` 发现差异时返回 1。

## 恢复到上一步

每次运行都显式指定清单。继续使用 `two.toml`，就回到了撤下两个直接用途、仍通过手册收录入门页的状态。选择 `catalog.toml` 可从最初状态重新规划。

```sh
meros-collections two.toml files kit
meros-collections catalog.toml records kit
```

如果把候选清单交给下游工具使用，记下它读的是哪一份。下游已制作或发出的材料需要单独处理。切换清单不会撤销这些操作。

[清单字段与全部命令](reference.md) · [脚本错误与保存结果](diagnostics.md)
