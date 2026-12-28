# 封面撤下了，为什么入门页还在

从[首页预览](../README.md#先预览再决定)接着做。留在刚才的临时目录，里面只有 `catalog.toml`。如果换了终端或想从头再来，重跑首页创建临时目录和清单的代码块即可。下面每一步都用已安装的 `meros-collections`。

## 先确认预览没有改清单

```sh
meros-collections catalog.toml records kit
meros-collections catalog.toml files kit
```

```text
chapters	book
cover	start.md
welcome	start.md
start.md
```

前三行是资料包的三条直接收录记录。最后一行是展开手册后的文件列表。无论有几条路径，`start.md` 只列一次。

## 清单有这份文件，磁盘上有吗

首页只写了清单。试着检查当前目录，下面这条命令应该**失败**。若你的脚本启用了遇错退出，请单独运行它。

```sh
meros-collections --diagnostic-format=json catalog.toml check .
```

退出码为 1，标准输出为空，标准错误说明目标缺失。

```json
{"action":"check_path","code":"collections.path_missing","command":"check","stage":"check"}
```

补上文件后再查。括号里的 `set -C` 防止覆盖同名普通文件，只在这一步生效。

```sh
(set -C; printf '# 入门\n' > start.md) &&
meros-collections catalog.toml check .
```

```text
ok collections=2 files=1 records=4 assignments=0
```

现在既知道清单如何收录文件，也知道文件确实存在。

## 撤回两次，沿剩余路径找到它

`withdraw` 一次撤回一条记录。每一步用上一步的新清单作输入，并指定尚不存在的输出文件名。如果写入出错，先按[保存结果](diagnostics.md#如何处理写入失败)核查目标。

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

第一次还有 `welcome`，所以 `direct=true`。第二次资料包已经没有直接指向入门页的记录，回执变为 `direct=false`。但后两行表明，资料包仍能经过 `chapters` 找到手册，再经过 `intro` 找到入门页。

## 切断最后一条路径

先在内存中预览，并让 `impact-check` 从剩余记录独立重算一次。

```sh
meros-collections two.toml impact-check kit chapters
```

```text
chapters	lost	start.md
```

这次要把整本手册撤出资料包。确认影响后再写新文件。

```sh
meros-collections two.toml withdraw chapters three.toml
meros-collections three.toml files kit
```

```text
withdrawn chapters direct=false
```

第二条命令成功且没有输出，说明资料包已空。手册本身还收录着入门页，磁盘上的文件也还在。

```sh
meros-collections three.toml files book
meros-collections three.toml check .
```

```text
start.md
ok collections=2 files=1 records=1 assignments=0
```

## 回到上一步

程序每次读取你指定的清单。继续使用 `two.toml` 即可恢复手册的收录。再用原件查一次最短路径，可以看到最初的封面记录也还在。

```sh
meros-collections two.toml files kit
meros-collections catalog.toml path kit start.md
```

```text
start.md
kit	cover	start.md
```

把清单交给其他工具时，记录它使用的文件名。改回前一份清单不会撤销下游已经打包或发出的材料。

接下来可以[只撤下入门页，保留常见问题](handbook.md)，或者查看[记录和成员的区别](membership.md)、[命令参数](reference.md)。
