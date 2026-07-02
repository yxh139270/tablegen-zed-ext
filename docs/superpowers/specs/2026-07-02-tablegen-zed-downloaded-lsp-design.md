# TableGen Zed Downloaded LSP Design

## 目标

让当前 TableGen Zed 扩展在远程 Linux `x86_64` 环境下提供可用的 `goto definition`，且不依赖远程机器预装 Rust/Cargo，也不依赖把 language server 二进制直接随扩展内容分发。

## 背景

当前第二阶段的 `goto definition` 逻辑已经在 `tablegen-lsp` Rust 项目内实现，并通过本地测试验证。但在实际 Zed 远程环境中，language server 启动链路暴露出两类问题：

1. 不能依赖远程环境的 `PATH` 里存在 `tablegen-lsp`
2. 不能依赖远程环境安装 Rust/Cargo 来执行 `cargo run`

在此之后，进一步验证表明“把预编译 `tablegen-lsp` 二进制直接提交到扩展仓库并期望它随 dev extension 一起可用”这条路线也不成立。Zed 官方文档明确要求：提供 language server 的扩展不应直接把 language server 随扩展一起分发，而应在运行时下载它，或检测用户环境里是否已安装。

因此，本设计将运行时策略调整为：扩展在启动 language server 时按平台下载预编译 `tablegen-lsp`，缓存到扩展可用目录，再从缓存路径启动。

## 方案概述

扩展在 `language_server_command` 中读取当前平台。如果平台是当前支持的远程 Linux `x86_64`，则先检查本地缓存路径中是否已存在 `tablegen-lsp`。如果不存在，就从固定的 release URL 下载预编译产物，解压或落盘到缓存路径，并设置可执行权限。之后扩展返回缓存文件的启动命令 `--stdio`。`tablegen-lsp` 本体继续沿用现有 LSP 初始化与 `textDocument/definition` 逻辑。

这个方案只解决当前已确认的阻塞点：远程 Linux 环境中无法依赖 Cargo，也无法直接把 language server 二进制当作扩展内容使用。它不引入多平台矩阵、自动升级策略或复杂缓存管理。

## 架构

### 1. 预编译产物来源

`tablegen-lsp` 的 Linux `x86_64` 预编译产物发布到固定位置，例如 GitHub Release。扩展只需要知道一个稳定 URL 模式，例如：

- `https://github.com/<owner>/<repo>/releases/download/<tag>/tablegen-lsp-linux-x86_64.gz`

具体归档格式可以是单文件压缩包（例如 `.gz`）或归档文件（例如 `.tar.gz`），但首版应选择最简单、最少解析步骤的一种格式。

### 2. 扩展侧下载与缓存

扩展侧 `src/lib.rs` 负责：

1. 读取 `current_platform()`
2. 对支持平台返回下载 URL 和缓存目标路径
3. 如果缓存文件不存在，则执行下载
4. 下载成功后写入缓存路径
5. 调用 `make_file_executable`
6. 返回 `zed::Command { command: <cached-binary>, args: ["--stdio"] }`

扩展不再：

- `worktree.which("tablegen-lsp")`
- `worktree.which("cargo")`
- `cargo run --manifest-path ...`
- 从扩展目录直接查找仓库内 bundled ELF binary

### 3. LSP 进程本体

`tablegen-lsp` 本体保持现有实现：

- 初始化 LSP capabilities
- 扫描工作区 `.td/.tdinc`
- 为 `def`、`class`、`multiclass` 建索引
- 处理 `textDocument/definition`

本次方案不改变 `tablegen-lsp` 协议逻辑，只改变它的获取与启动方式。

## 文件布局

### 保留文件

- `src/lib.rs`
- `tablegen-lsp/Cargo.toml`
- `tablegen-lsp/src/main.rs`
- `tablegen-lsp/src/index.rs`
- `tablegen-lsp/src/goto_definition.rs`

### 修改文件

- `src/lib.rs`
  - 根据平台生成下载 URL
  - 生成缓存路径
  - 下载并缓存 binary
  - 设置可执行权限
  - 返回启动命令

- `README.md`
  - 说明当前第二阶段通过运行时下载预编译 `tablegen-lsp` 工作
  - 说明当前只验证并支持远程 Linux `x86_64`
  - 更新手动验证步骤

### 移除运行时依赖

- 不再把 `binaries/tablegen-lsp/linux-x86_64/tablegen-lsp` 作为运行时启动来源

本设计不要求立即删除仓库里已经生成的 binary 文件，但它不再是启动链路的依赖点，也不再作为最终设计的一部分。

## 缓存路径

扩展需要选择一个稳定、可重复使用的缓存路径。首版设计采用“扩展可访问的本地缓存目录 + 平台子目录”的形式，例如：

- `<extension-cache>/tablegen-lsp/linux-x86_64/tablegen-lsp`

缓存路径必须满足：

- 同一台远程机器可复用
- 不依赖用户项目 worktree 根目录
- 不依赖扩展上传目录中临时存在的仓库文件

如果 `zed_extension_api` 提供直接可写缓存目录，应优先使用；否则使用扩展进程当前可写目录下的固定子目录。

## 下载数据流

1. Zed 打开 `TableGen` 文件
2. 扩展进入 `language_server_command`
3. 扩展调用 `current_platform()`
4. 如果是支持的远程 Linux `x86_64`：
   - 计算缓存目标路径
   - 检查缓存 binary 是否已存在
   - 如果不存在：
     - 从固定 release URL 下载预编译产物
     - 解压或落盘到缓存路径
     - 调用 `make_file_executable`
   - 如果已存在：
     - 直接复用缓存文件
   - 返回 `zed::Command { command: <cached-binary>, args: ["--stdio"] }`
5. Zed 启动缓存下来的 `tablegen-lsp`
6. `tablegen-lsp` 继续处理 `initialize` 和 `textDocument/definition`

## 失败处理

### 平台不支持

若当前平台不是受支持的远程 Linux `x86_64`，扩展直接返回清晰错误，例如：

- `unsupported platform: only linux-x86_64 is supported`

### 下载失败

若下载 release 产物失败，扩展直接返回清晰错误，例如：

- `failed to download tablegen-lsp from <url>`

### 解压或写入失败

若下载成功但解压、落盘或写入缓存路径失败，扩展直接返回清晰错误，例如：

- `failed to unpack tablegen-lsp archive`
- `failed to write tablegen-lsp to cache`

### 可执行权限失败

若 `make_file_executable` 失败，扩展直接把错误返回给 Zed，不做吞错或隐式回退。

### LSP 本体运行失败

若 `tablegen-lsp` 进程成功启动但内部初始化失败，则保持现有 `tablegen-lsp` 行为，由 Zed 日志呈现错误。本次不在扩展侧增加额外恢复逻辑。

## 范围约束

### 本次明确包含

- 远程 Linux `x86_64` 平台下运行时下载 `tablegen-lsp`
- 扩展侧平台判断、URL 构造、缓存路径构造
- 缓存命中与首次下载两条启动链路
- 现有 `goto definition` 启动链路打通

### 本次明确不包含

- Windows/macOS 支持
- 多平台矩阵打包
- 自动升级检查
- 复杂缓存清理策略
- `include` 跳转
- 引用查找、补全、诊断、重命名、悬停

## 测试设计

### 保留现有 `tablegen-lsp` 测试

保留当前 Rust 测试覆盖：

- 符号索引
- 定义查询
- `Location` 构造

这些测试继续验证 `tablegen-lsp` 协议层逻辑，不受下载策略变更影响。

### 扩展侧新增最小测试

扩展侧只测试纯函数和最小命令构造：

- 给定 `Linux x86_64` 平台时生成正确下载 URL
- 给定缓存根路径时生成正确缓存 binary 路径
- 缓存文件已存在时返回 `--stdio` 命令
- 不支持平台时返回 `unsupported platform`

不做真实网络下载的自动化测试。下载、解压和缓存命中通过手动验证确认。

## 手动验证

1. 扩展第一次启动时触发下载 `tablegen-lsp`
2. 查看日志，确认不再出现：
   - `cargo not found`
   - `tablegen-lsp not found`
3. 查看日志，确认出现下载成功或已命中缓存的记录
4. 打开 `tablegen-lsp/tests/fixtures/refs.td`
5. 在 `MyDialect`、`MyBinaryOp`、`My_Op` 上执行 `go to definition`
6. 确认跳到 `tablegen-lsp/tests/fixtures/defs.td`

## 成功标准

- 远程 Linux `x86_64` 下 language server 可自动准备完成
- 无需远程 Cargo
- Zed 能成功启动 `tablegen-lsp`
- `goto definition` 对三个示例符号生效

## 后续演进

若后续需要正式发布插件，可在当前设计基础上继续演进：

1. 增加更多平台产物
2. 为下载产物增加版本校验和缓存失效策略
3. 增加 release 自动发布流程

在此之前，运行时下载并缓存 Linux `x86_64` 预编译 `tablegen-lsp` 是当前最符合 Zed 官方扩展模型、且最能匹配现有远程开发环境的实现路径。
