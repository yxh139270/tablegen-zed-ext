# TableGen Zed Downloaded LSP Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 让当前 TableGen Zed 扩展在远程 Linux `x86_64` 环境下通过运行时下载并缓存预编译 `tablegen-lsp` 提供可用的 `goto definition`，不再依赖远程 Cargo，也不再依赖仓库内 bundled binary。

**Architecture:** 保留现有 `tablegen-lsp` Rust 项目与定义跳转协议实现，只替换扩展侧 language server 启动链路。根扩展 `src/lib.rs` 负责按平台生成 release 下载 URL、把预编译产物下载到扩展工作目录内的缓存子路径、设置可执行权限，并返回缓存 binary 的 `--stdio` 命令；`tablegen-lsp` 本体代码不做协议层修改。

**Tech Stack:** Zed Extension API 0.1.0, Rust, `download_file`, `make_file_executable`, `set_language_server_installation_status`, cargo test, cargo check

---

### Task 1: 先用测试锁定下载版启动路径和平台分发

**Files:**
- Modify: `src/lib.rs:1-165`
- Test: `src/lib.rs:80-165`

- [ ] **Step 1: 先把根扩展测试改成描述下载版命令构造的失败测试**

```rust
#[cfg(test)]
mod tests {
    use super::{
        cached_binary_path, command_for_binary_path, download_url_for_platform,
        relative_cache_binary_path,
    };
    use zed_extension_api as zed;

    #[test]
    fn builds_cached_binary_command_for_linux_worktree() {
        let command = command_for_binary_path(
            "tablegen-lsp/linux-x86_64/tablegen-lsp".into(),
        );

        assert_eq!(command.command, "tablegen-lsp/linux-x86_64/tablegen-lsp");
        assert_eq!(command.args, vec!["--stdio"]);
        assert!(command.env.is_empty());
    }

    #[test]
    fn uses_linux_x86_64_download_url() {
        let url = download_url_for_platform(zed::Os::Linux, zed::Architecture::X8664)
            .expect("linux release url exists");

        assert_eq!(
            url,
            "https://github.com/yxh139270/tablegen-zed-ext/releases/download/tablegen-lsp-v0.1.0/tablegen-lsp-linux-x86_64.gz"
        );
    }

    #[test]
    fn uses_linux_x86_64_relative_cache_path() {
        let path = relative_cache_binary_path(zed::Os::Linux, zed::Architecture::X8664)
            .expect("linux cache path exists");

        assert_eq!(path, "tablegen-lsp/linux-x86_64/tablegen-lsp");
    }

    #[test]
    fn rejects_unsupported_platform() {
        let error = download_url_for_platform(zed::Os::Mac, zed::Architecture::Aarch64)
            .expect_err("mac is unsupported");

        assert_eq!(error, "unsupported platform: only linux-x86_64 is supported");
    }

    #[test]
    fn builds_cached_binary_path_from_relative_cache_path() {
        let binary_path = cached_binary_path("tablegen-lsp/linux-x86_64/tablegen-lsp")
            .expect("relative cache path should be accepted");

        assert_eq!(binary_path, "tablegen-lsp/linux-x86_64/tablegen-lsp");
    }
}
```

- [ ] **Step 2: 运行测试，确认当前实现仍然依赖 bundled binary，因此新测试失败**

Run: `cargo test uses_linux_x86_64_download_url -- --exact`
Expected: FAIL，提示 `download_url_for_platform` 尚未实现

- [ ] **Step 3: 在 `src/lib.rs` 中实现最小纯函数，不引入下载逻辑，只先替换平台映射和缓存路径构造**

```rust
use std::path::Path;
use zed_extension_api as zed;

const TABLEGEN_LSP_RELEASE_TAG: &str = "tablegen-lsp-v0.1.0";

struct TableGenExtension;

impl zed::Extension for TableGenExtension {
    fn new() -> Self {
        Self
    }

    fn language_server_command(
        &mut self,
        language_server_id: &zed::LanguageServerId,
        _worktree: &zed::Worktree,
    ) -> zed::Result<zed::Command> {
        if language_server_id.as_ref() != "tablegen-lsp" {
            return Err("unknown language server".into());
        }

        let (os, architecture) = zed::current_platform();
        let relative_path = relative_cache_binary_path(os, architecture)?;
        Ok(command_for_binary_path(cached_binary_path(relative_path)?))
    }
}

zed::register_extension!(TableGenExtension);

fn command_for_binary_path(binary_path: String) -> zed::Command {
    zed::Command {
        command: binary_path,
        args: vec!["--stdio".into()],
        env: vec![],
    }
}

fn download_url_for_platform(
    os: zed::Os,
    architecture: zed::Architecture,
) -> zed::Result<&'static str> {
    match (os, architecture) {
        (zed::Os::Linux, zed::Architecture::X8664) => Ok(
            "https://github.com/yxh139270/tablegen-zed-ext/releases/download/tablegen-lsp-v0.1.0/tablegen-lsp-linux-x86_64.gz",
        ),
        _ => Err("unsupported platform: only linux-x86_64 is supported".into()),
    }
}

fn relative_cache_binary_path(
    os: zed::Os,
    architecture: zed::Architecture,
) -> zed::Result<&'static str> {
    match (os, architecture) {
        (zed::Os::Linux, zed::Architecture::X8664) => {
            Ok("tablegen-lsp/linux-x86_64/tablegen-lsp")
        }
        _ => Err("unsupported platform: only linux-x86_64 is supported".into()),
    }
}

fn cached_binary_path(relative_path: &str) -> zed::Result<String> {
    if Path::new(relative_path).is_absolute() {
        return Err("cache path must be relative to extension working directory".into());
    }

    Ok(relative_path.to_string())
}
```

- [ ] **Step 4: 运行测试，确认平台分发和缓存路径纯函数通过**

Run: `cargo test uses_linux_x86_64_download_url -- --exact && cargo test uses_linux_x86_64_relative_cache_path -- --exact && cargo test rejects_unsupported_platform -- --exact`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add src/lib.rs
git commit -m "test: lock downloaded lsp path mapping"
```

### Task 2: 用 TDD 接入下载、缓存和安装状态更新

**Files:**
- Modify: `src/lib.rs:1-220`
- Test: `src/lib.rs:80-220`

- [ ] **Step 1: 新增失败测试，锁定缓存命中时直接返回 `--stdio` 命令**

```rust
#[test]
fn returns_cached_command_when_binary_already_exists() {
    let cache_dir = std::env::temp_dir().join("tablegen-zed-ext-tests");
    let binary_path = cache_dir.join("tablegen-lsp/linux-x86_64/tablegen-lsp");

    std::fs::create_dir_all(binary_path.parent().unwrap()).unwrap();
    std::fs::write(&binary_path, b"#!/bin/sh\n").unwrap();

    let command = command_from_cache_if_present(binary_path.to_str().unwrap())
        .expect("cached binary should produce command")
        .expect("command should exist");

    assert_eq!(command.command, binary_path.to_str().unwrap());
    assert_eq!(command.args, vec!["--stdio"]);
}
```

- [ ] **Step 2: 再写一个失败测试，锁定缺失缓存时返回 `None` 而不是报 bundled 错误**

```rust
#[test]
fn reports_missing_cache_as_not_installed() {
    let maybe_command = command_from_cache_if_present(
        "/definitely/missing/tablegen-lsp/linux-x86_64/tablegen-lsp",
    )
    .expect("missing cache should not be an error");

    assert!(maybe_command.is_none());
}
```

- [ ] **Step 3: 运行测试，确认当前实现没有缓存辅助函数而失败**

Run: `cargo test returns_cached_command_when_binary_already_exists -- --exact`
Expected: FAIL，提示 `command_from_cache_if_present` 尚未实现

- [ ] **Step 4: 实现缓存命中辅助函数和安装状态封装**

```rust
fn command_from_cache_if_present(binary_path: &str) -> zed::Result<Option<zed::Command>> {
    if Path::new(binary_path).exists() {
        return Ok(Some(command_for_binary_path(binary_path.to_string())));
    }

    Ok(None)
}

fn set_downloading_status(language_server_id: &zed::LanguageServerId) {
    zed::set_language_server_installation_status(
        language_server_id,
        &zed::LanguageServerInstallationStatus::Downloading,
    );
}

fn set_failed_status(language_server_id: &zed::LanguageServerId, message: &str) {
    zed::set_language_server_installation_status(
        language_server_id,
        &zed::LanguageServerInstallationStatus::Failed(message.to_string()),
    );
}

fn clear_installation_status(language_server_id: &zed::LanguageServerId) {
    zed::set_language_server_installation_status(
        language_server_id,
        &zed::LanguageServerInstallationStatus::None,
    );
}
```

- [ ] **Step 5: 写失败测试，锁定下载路径、文件类型和最终命令输出**

```rust
#[test]
fn uses_gzip_download_for_linux_release() {
    let request = download_request(zed::Os::Linux, zed::Architecture::X8664)
        .expect("linux request should exist");

    assert_eq!(
        request.url,
        "https://github.com/yxh139270/tablegen-zed-ext/releases/download/tablegen-lsp-v0.1.0/tablegen-lsp-linux-x86_64.gz"
    );
    assert_eq!(request.destination_path, "tablegen-lsp/linux-x86_64/tablegen-lsp");
    assert_eq!(request.file_type, zed::DownloadedFileType::Gzip);
}
```

- [ ] **Step 6: 再写一个失败测试，锁定下载失败错误信息**

```rust
#[test]
fn formats_download_failure_message() {
    let error = format_download_error(
        "https://example.invalid/tablegen-lsp-linux-x86_64.gz",
        "connection refused",
    );

    assert_eq!(
        error,
        "failed to download tablegen-lsp from https://example.invalid/tablegen-lsp-linux-x86_64.gz: connection refused"
    );
}
```

- [ ] **Step 7: 运行测试，确认下载请求结构和错误格式化函数尚未实现**

Run: `cargo test uses_gzip_download_for_linux_release -- --exact && cargo test formats_download_failure_message -- --exact`
Expected: FAIL，提示 `download_request` 和 `format_download_error` 尚未实现

- [ ] **Step 8: 实现最小下载请求结构、下载辅助函数和 `language_server_command` 主流程**

```rust
struct DownloadRequest {
    url: &'static str,
    destination_path: &'static str,
    file_type: zed::DownloadedFileType,
}

fn download_request(
    os: zed::Os,
    architecture: zed::Architecture,
) -> zed::Result<DownloadRequest> {
    Ok(DownloadRequest {
        url: download_url_for_platform(os, architecture)?,
        destination_path: relative_cache_binary_path(os, architecture)?,
        file_type: zed::DownloadedFileType::Gzip,
    })
}

fn format_download_error(url: &str, error: &str) -> String {
    format!("failed to download tablegen-lsp from {url}: {error}")
}

fn ensure_tablegen_lsp_available(
    language_server_id: &zed::LanguageServerId,
    os: zed::Os,
    architecture: zed::Architecture,
) -> zed::Result<String> {
    let request = download_request(os, architecture)?;
    let binary_path = cached_binary_path(request.destination_path)?;

    if let Some(command) = command_from_cache_if_present(&binary_path)? {
        return Ok(command.command);
    }

    set_downloading_status(language_server_id);
    if let Err(error) = zed::download_file(request.url, request.destination_path, request.file_type) {
        let message = format_download_error(request.url, &error);
        set_failed_status(language_server_id, &message);
        return Err(message);
    }

    zed::make_file_executable(&binary_path)
        .map_err(|error| format!("failed to make cached tablegen-lsp executable: {error}"))?;

    clear_installation_status(language_server_id);
    Ok(binary_path)
}

impl zed::Extension for TableGenExtension {
    fn new() -> Self {
        Self
    }

    fn language_server_command(
        &mut self,
        language_server_id: &zed::LanguageServerId,
        _worktree: &zed::Worktree,
    ) -> zed::Result<zed::Command> {
        if language_server_id.as_ref() != "tablegen-lsp" {
            return Err("unknown language server".into());
        }

        let (os, architecture) = zed::current_platform();
        let binary_path = ensure_tablegen_lsp_available(language_server_id, os, architecture)?;
        Ok(command_for_binary_path(binary_path))
    }
}
```

- [ ] **Step 9: 运行根扩展测试和编译检查，确认下载版启动链路通过**

Run: `cargo test --lib && cargo check`
Expected: PASS，根扩展测试全部通过，`cargo check` 退出码为 `0`

- [ ] **Step 10: Commit**

```bash
git add src/lib.rs
git commit -m "feat: download and cache tablegen lsp"
```

### Task 3: 更新 README 为下载缓存方案并补手动验证步骤

**Files:**
- Modify: `README.md:1-52`
- Test: `README.md:1-52`

- [ ] **Step 1: 先写失败检查，确认 README 仍在描述 bundled binary 路线**

Run: `rg -n "binaries/tablegen-lsp|预编译 language server|重新生成该二进制" README.md`
Expected: PASS，能匹配旧的 bundled 说明，证明 README 尚未切换到下载缓存方案

- [ ] **Step 2: 把 README 第二阶段说明改成运行时下载并缓存**

```markdown
## 第二阶段手动验证

当前第二阶段的定义跳转通过扩展在运行时下载并缓存预编译 `tablegen-lsp` 提供。

当前仅验证并支持远程 Linux `x86_64` 环境。

在 Zed 中手动验证时：

1. 在 Zed 中执行 `zed: install dev extension`
2. 打开任意 `TableGen` 文件，触发 `tablegen-lsp` 首次下载
3. 查看日志，确认不再出现 `cargo not found` 或 `tablegen-lsp not found`
4. 查看日志，确认出现下载成功或缓存命中的记录
5. 打开 `tablegen-lsp/tests/fixtures/refs.td`
6. 将光标放在 `MyDialect`、`MyBinaryOp` 或 `My_Op` 上
7. 执行 `editor: go to definition`
8. 确认跳到 `tablegen-lsp/tests/fixtures/defs.td` 中对应定义位置
```

- [ ] **Step 3: 运行文本检查，确认 README 已不再依赖 bundled binary 说明**

Run: `rg -n "binaries/tablegen-lsp|重新生成该二进制" README.md`
Expected: FAIL，无匹配

- [ ] **Step 4: Commit**

```bash
git add README.md
git commit -m "docs: describe downloaded tablegen lsp"
```

### Task 4: 端到端验证下载版启动链路

**Files:**
- Verify: `src/lib.rs:1-220`
- Verify: `README.md:1-52`
- Verify: `tablegen-lsp/tests/fixtures/defs.td`
- Verify: `tablegen-lsp/tests/fixtures/refs.td`

- [ ] **Step 1: 运行 `tablegen-lsp` 现有测试，确认协议逻辑未受扩展侧改动影响**

Run: `cargo test --manifest-path "tablegen-lsp/Cargo.toml"`
Expected: PASS

- [ ] **Step 2: 运行根扩展测试和编译检查，确认下载缓存逻辑可编译**

Run: `cargo test --lib && cargo check`
Expected: PASS

- [ ] **Step 3: 在远程 Zed 中重新安装 dev extension 并触发首次下载**

Run: `zed: install dev extension`
Expected: 扩展成功安装，首次打开 `TableGen` 文件时触发 `tablegen-lsp` 下载

- [ ] **Step 4: 在远程日志中确认旧错误已消失**

Run: 查看 Zed 日志
Expected: 不再出现 `cargo not found`、`tablegen-lsp not found`、`bundled tablegen-lsp not found`

- [ ] **Step 5: 在远程日志中确认下载或缓存命中记录出现**

Run: 查看 Zed 日志
Expected: 出现下载成功、可执行权限设置成功或缓存命中相关记录

- [ ] **Step 6: 在 `refs.td` 中执行定义跳转并确认落点正确**

Run: 在 Zed 中打开 `tablegen-lsp/tests/fixtures/refs.td`，对 `MyDialect`、`MyBinaryOp`、`My_Op` 执行 `editor: go to definition`
Expected: 三个符号都跳转到 `tablegen-lsp/tests/fixtures/defs.td` 中对应定义位置

- [ ] **Step 7: Commit**

```bash
git add src/lib.rs README.md
git commit -m "test: verify downloaded tablegen lsp workflow"
```
