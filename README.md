# tablegen-zed-ext

Zed 编辑器的 MLIR TableGen 扩展。

## 当前能力

- 支持 `.td` 与 `.tdinc` 文件识别
- 支持基础语法高亮
- 支持基础括号匹配与最小缩进规则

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

## 后续计划

第二阶段将通过接入 language server 提供跳转到定义能力。
