# tablegen-zed-ext

Zed 编辑器的 MLIR TableGen 扩展。

## 当前能力

- 支持 `.td` 与 `.tdinc` 文件识别
- 支持基础语法高亮
- 支持基础括号匹配与最小缩进规则
- 支持 `def`、`class`、`multiclass` 的工作区定义跳转

## 本地安装

1. 在 Zed 中执行 `zed: install dev extension`
2. 选择当前仓库目录

## 手动验证

1. 打开 `test/fixtures/basic.td`
2. 确认 `include`、`class`、`def`、`multiclass`、字符串、注释具有高亮
3. 确认 `{}`、`()`、`[]`、`<>` 具有基础括号配对效果
4. 在块内换行时确认存在基础自动缩进行为
5. 打开 `test/fixtures/include.tdinc`
6. 确认 `.tdinc` 被识别为 `TableGen`

## 第二阶段手动验证

当前第二阶段的定义跳转改为在运行时下载并缓存 `tablegen-lsp` language server。

当前仅验证并支持远程 Linux `x86_64` 环境。

在 Zed 中手动验证时：

1. 在 Zed 中执行 `zed: install dev extension`
2. 首次打开任意 `.td` 文件，确认触发 `tablegen-lsp` 下载
3. 查看日志，确认不再出现 `cargo not found` 或 `tablegen-lsp not found`
4. 查看日志，确认出现下载成功或缓存命中的相关记录
5. 打开 `tablegen-lsp/tests/fixtures/refs.td`
6. 将光标放在 `MyDialect`、`MyBinaryOp` 或 `My_Op` 上
7. 执行 `editor: go to definition`
8. 确认跳到 `tablegen-lsp/tests/fixtures/defs.td` 中对应定义位置

## 后续计划

后续可继续补充 `include` 跳转、引用查找、补全和诊断等能力。
