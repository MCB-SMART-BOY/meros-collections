# 错误与恢复

命令失败后，先确认是否已写出新清单。默认提示便于本机查错，可能含文件名和本地路径。脚本可将 `--diagnostic-format=json` 放在清单路径前或清单路径与命令之间。选项仅改变失败诊断，成功输出保持原格式。

以下命令接着[首页的临时目录](../README.md#先预览再决定)运行，使用原始 `catalog.toml`。若刚完成[手册指南](handbook.md)，也可以留在那份清单所在的目录。请在交互终端逐块运行，标注为预期失败的命令会使启用 `set -e` 的脚本退出。

## 区分重复撤回和记录缺失

下面两条预览都预期返回 1，标准输出为空，各在标准错误写一行 JSON。

```sh
meros-collections --diagnostic-format=json catalog.toml impact-check kit cover cover
```

```json
{"action":"remove_duplicate","code":"collections.repeated_withdrawal","command":"impact-check","first_step":1,"stage":"withdraw","step":2}
```

第 1 步已经撤回过这条记录。去掉第 2 步的重复参数，或者回到原清单重新安排步骤。再试一个清单中从未声明的记录名。

```sh
meros-collections --diagnostic-format=json catalog.toml impact-check kit cover absent
```

```json
{"action":"check_record","code":"collections.missing_record","command":"impact-check","stage":"withdraw","step":2}
```

这次先核对第 2 步的拼写和所选清单。查看记录，换成确实存在的 `welcome`，再预览。

```sh
meros-collections catalog.toml records kit
meros-collections catalog.toml impact-check kit cover welcome
```

```text
chapters	book
cover	start.md
welcome	start.md
cover	unchanged
welcome	unchanged
```

## 目标已存在时怎么办

先在新目录保存一份候选清单。

```sh
out=$(mktemp -d) &&
meros-collections catalog.toml withdraw cover "$out/one.toml"
```

```text
withdrawn cover direct=true
```

仅在得到上方回执后继续。下一条故意重复使用同一个目标名。这一步预期失败，退出码为 1。

```sh
test -f "$out/one.toml" &&
meros-collections --diagnostic-format=json catalog.toml withdraw welcome "$out/one.toml"
```

```json
{"action":"choose_new_destination","code":"collections.destination_exists","command":"withdraw","outcome":"not_saved","stage":"save"}
```

`not_saved` 描述本次写入。先核对旧文件里的 `welcome` 还在。要沿用第一步的结果，把它作为输入，另选新目标。

```sh
meros-collections "$out/one.toml" records kit &&
meros-collections "$out/one.toml" withdraw welcome "$out/two.toml" &&
meros-collections "$out/two.toml" path kit start.md
```

```text
chapters	book
welcome	start.md
withdrawn welcome direct=false
kit	chapters	book
book	intro	start.md
```

## 如何处理写入失败

`withdraw` 先在内存中编辑清单，重新解析并核实只去掉了指定记录。随后在目标目录写完并同步临时文件，再以拒绝覆盖已有路径的方式生成新清单。最后将回执写到标准输出。**退出码 1 也可能已经生成新清单。**

| `code` | `stage` | `outcome` | `action` 与处理 |
| --- | --- | --- | --- |
| `collections.destination_exists` | `save` | `not_saved` | `choose_new_destination` 保留已有目标。先确认它的来源，需要另存时选择新文件名 |
| `collections.write_failed` | `save` | `not_saved` | `check_destination` 检查目标目录是否存在、是否可写及空间是否充足 |
| `collections.save_failed` | `save` | `unknown` | `inspect_destination` 无法确认新清单是否生成。先查看目标和内容，停止自动重试 |
| `collections.receipt_failed` | `output` | `saved` | `inspect_destination` 新清单已保存，回执输出中断。直接检查新清单，避免重复撤回 |

核查新清单时，先比较原件与目标的差异，再运行 `check`、`records`、`files` 复核声明、收录和可达文件。做法见[逐步撤回与恢复](walkthrough.md#回到上一步)。如果进程被中断、没有收到完整 JSON 或遇到未知结果，先按结果不明处理。不要根据是否有回执自动再次提交写入。

清理临时文件也失败时，同一行额外给出 `warning=collections.cleanup_failed`，主错误和保存结果不变。请在目标目录核查 `.meros-collections-` 开头的残留文件，避免误删其他进程正在使用的文件。文件系统需支持拒绝覆盖的重命名或硬链接。程序不保证突然断电后目录项仍然持久。

## 其他原因和位置

脚本按 `code` 分支。`stage` 表示阶段，`action` 表示建议操作。`command` 仅在已识别命令时提供。不要依赖字段顺序或本地提示文字。诊断不回显路径、输入名称、清单片段、内部对象编号或底层错误文本。正常查询结果仍可能包含文件名。

先检查参数编码、命令、数量和集合运算模式，随后才读清单。下表省略 `code` 的 `collections.` 前缀。

| 原因 | 建议操作 | 要核对的内容 |
| --- | --- | --- |
| `usage`、`invalid_encoding` | `fix_arguments` | 用法、参数个数、模式和 UTF-8 编码 |
| `read_failed` | `check_manifest` | 清单路径、读取权限、UTF-8 编码 |
| `invalid_manifest` | `edit_manifest` | TOML 语法和字段，记录值需要两个字符串。可选的 `byte_offset` 为从 0 开始的字节位置 |
| `duplicate_item` | `edit_manifest` | `first` 与 `duplicate` 各含 `kind` 和 `index`。先遍历 `collection` 再遍历 `file`，两个数组各从 0 计数 |
| `invalid_name`、`invalid_path` | `edit_manifest` | [名称和相对路径规则](reference.md#清单) |
| `missing_owner`、`duplicate_owner` | `edit_manifest` | 删除空的维护声明或移除重复负责人 |
| `unknown_item`、`expected_collection`、`expected_file` | `check_item` | 检查项是否声明、类型是否匹配。`stage=manifest` 检查清单引用，`stage=query` 检查命令参数 |
| `path_missing`、`metadata_failed`、`not_directory`、`not_file` | `check_path` | 根目录、文件是否存在、访问权限和文件类型 |
| `missing_record` | `check_record` | 核对记录名。预览的 `step` 从 1 开始，标出首次失败的位置 |
| `repeated_withdrawal` | `remove_duplicate` | 保留 `first_step`，删除 `step` 所指的重复参数 |
| `edit_failed` | `inspect_manifest` | 检查原件 TOML 是否能正常编辑 |
| `output_failed` | `check_output` | 确认下游仍在读取，检查重定向或管道。输出中断时已传送的字节无法撤回 |

收到 `report_issue` 时保留原件，记录程序版本和 JSON 诊断。`binding_conflict`、`store_failed` 表示内部绑定或存储操作失败。`relation_table_failed` 与 `relation_failed` 分别指核对整表或具体关系时失败，`role` 区分 `records` 和 `owners`。`edited_manifest_invalid` 指编辑后的清单无法解析，`verification_failed` 的 `check` 标出未通过的核对项。报告问题时请用最小的合成清单重现，避免公开项目文件或本地日志。

[首页](../README.md) · [清单和命令](reference.md) · [开发与验收](development.md)
