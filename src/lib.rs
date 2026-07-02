use zed_extension_api as zed;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

struct TableGenExtension;

struct DownloadRequest {
    url: &'static str,
    path: &'static str,
    file_type: zed::DownloadedFileType,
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

zed::register_extension!(TableGenExtension);

fn command_for_binary_path(binary_path: String) -> zed::Command {
    zed::Command {
        command: binary_path,
        args: vec!["--stdio".into()],
        env: vec![],
    }
}

#[cfg(unix)]
fn cached_binary_exists_and_is_usable(path: &std::path::Path) -> bool {
    path.metadata()
        .map(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn cached_binary_exists_and_is_usable(path: &std::path::Path) -> bool {
    path.is_file()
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

fn command_from_cache_if_present(binary_path: &str) -> zed::Result<Option<zed::Command>> {
    let path = std::path::Path::new(binary_path);
    let is_executable_file = cached_binary_exists_and_is_usable(path);

    Ok(is_executable_file.then(|| command_for_binary_path(binary_path.to_string())))
}

fn set_downloading_status(language_server_id: &zed::LanguageServerId) {
    zed::set_language_server_installation_status(
        language_server_id,
        &zed::LanguageServerInstallationStatus::Downloading,
    );
}

fn set_failed_status(language_server_id: &zed::LanguageServerId, error: String) {
    zed::set_language_server_installation_status(
        language_server_id,
        &zed::LanguageServerInstallationStatus::Failed(error),
    );
}

fn clear_installation_status(language_server_id: &zed::LanguageServerId) {
    zed::set_language_server_installation_status(
        language_server_id,
        &zed::LanguageServerInstallationStatus::None,
    );
}

fn download_request(os: zed::Os, architecture: zed::Architecture) -> zed::Result<DownloadRequest> {
    Ok(DownloadRequest {
        url: download_url_for_platform(os, architecture)?,
        path: relative_cache_binary_path(os, architecture)?,
        file_type: zed::DownloadedFileType::Gzip,
    })
}

fn format_download_error(url: &str, _path: &str, error: &str) -> String {
    format!("failed to download tablegen-lsp from {url}: {error}")
}

fn ensure_tablegen_lsp_available(
    language_server_id: &zed::LanguageServerId,
    os: zed::Os,
    architecture: zed::Architecture,
) -> zed::Result<String> {
    let request = download_request(os, architecture)?;
    let binary_path = cached_binary_path(request.path)?;

    if let Some(command) = command_from_cache_if_present(&binary_path)? {
        clear_installation_status(language_server_id);
        return Ok(command.command);
    }

    set_downloading_status(language_server_id);

    if let Err(error) = zed::download_file(request.url, &binary_path, request.file_type) {
        let formatted_error = format_download_error(request.url, &binary_path, &error);
        set_failed_status(language_server_id, formatted_error.clone());
        return Err(formatted_error);
    }

    if let Err(error) = zed::make_file_executable(&binary_path) {
        let formatted_error = format!(
            "failed to make downloaded tablegen-lsp executable at {binary_path}: {error}"
        );
        set_failed_status(language_server_id, formatted_error.clone());
        return Err(formatted_error);
    }

    clear_installation_status(language_server_id);
    Ok(binary_path)
}

fn relative_cache_binary_path(os: zed::Os, architecture: zed::Architecture) -> zed::Result<&'static str> {
    match (os, architecture) {
        (zed::Os::Linux, zed::Architecture::X8664) => {
            Ok("tablegen-lsp/linux-x86_64/tablegen-lsp")
        }
        _ => Err("unsupported platform: only linux-x86_64 is supported".into()),
    }
}

fn cached_binary_path(relative_path: &str) -> zed::Result<String> {
    let path = std::path::Path::new(relative_path);
    if path.as_os_str().is_empty() || path == std::path::Path::new(".") {
        return Err("cache path must stay within the extension working directory".into());
    }

    if path.is_absolute() {
        return Err("cache path must stay within the extension working directory".into());
    }

    if path.components().any(|component| {
        matches!(component, std::path::Component::ParentDir | std::path::Component::RootDir)
    }) {
        return Err("cache path must stay within the extension working directory".into());
    }

    
    Ok(relative_path.to_string())
}

#[cfg(test)]
mod tests {
    use super::{
        cached_binary_path, command_for_binary_path, command_from_cache_if_present,
        download_request, download_url_for_platform, format_download_error,
        relative_cache_binary_path,
    };
    use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    use zed_extension_api as zed;

    fn unique_test_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time should be after unix epoch")
            .as_nanos();
        std::env::temp_dir().join(format!("tablegen-zed-ext-{name}-{nanos}"))
    }

    #[test]
    fn builds_cached_binary_command_for_linux_worktree() {
        let command = command_for_binary_path("tablegen-lsp/linux-x86_64/tablegen-lsp".into());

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
    fn rejects_unsupported_platform_for_relative_cache_path() {
        let error = relative_cache_binary_path(zed::Os::Mac, zed::Architecture::Aarch64)
            .expect_err("mac cache path is unsupported");

        assert_eq!(error, "unsupported platform: only linux-x86_64 is supported");
    }

    #[test]
    fn accepts_safe_relative_cache_binary_path() {
        let binary_path = cached_binary_path("tablegen-lsp/linux-x86_64/tablegen-lsp")
            .expect("relative cache path should be accepted");

        assert_eq!(binary_path, "tablegen-lsp/linux-x86_64/tablegen-lsp");
    }

    #[test]
    fn rejects_parent_traversal_in_relative_cache_binary_path() {
        let error = cached_binary_path("../tablegen-lsp")
            .expect_err("parent traversal must be rejected");

        assert_eq!(
            error,
            "cache path must stay within the extension working directory"
        );
    }

    #[test]
    fn rejects_absolute_relative_cache_binary_path() {
        let error = cached_binary_path("/tmp/tablegen-lsp")
            .expect_err("absolute path must be rejected");

        assert_eq!(
            error,
            "cache path must stay within the extension working directory"
        );
    }

    #[test]
    fn rejects_empty_relative_cache_binary_path() {
        let error = cached_binary_path("").expect_err("empty path must be rejected");

        assert_eq!(
            error,
            "cache path must stay within the extension working directory"
        );
    }

    #[test]
    fn rejects_current_dir_relative_cache_binary_path() {
        let error = cached_binary_path(".").expect_err("current dir path must be rejected");

        assert_eq!(
            error,
            "cache path must stay within the extension working directory"
        );
    }

    #[test]
    #[cfg(unix)]
    fn returns_none_when_cached_binary_file_is_not_executable() {
        let binary_path = unique_test_path("cached-binary-not-executable");
        fs::write(&binary_path, b"#!/bin/sh\n").expect("test binary file should be created");

        let command = command_from_cache_if_present(binary_path.to_str().expect("utf-8 path"))
            .expect("non-executable cache lookup should not be an error");

        assert!(command.is_none());

        fs::remove_file(&binary_path).expect("test binary file should be removed");
    }

    #[test]
    #[cfg(unix)]
    fn returns_cached_command_when_binary_file_is_executable() {
        let binary_path = unique_test_path("cached-binary-present");
        fs::write(&binary_path, b"#!/bin/sh\n").expect("test binary file should be created");
        let mut permissions = fs::metadata(&binary_path)
            .expect("test binary metadata should exist")
            .permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&binary_path, permissions)
            .expect("test binary should be made executable");

        let command = command_from_cache_if_present(binary_path.to_str().expect("utf-8 path"))
            .expect("cached binary should build a command")
            .expect("command should be returned when cache exists");

        assert_eq!(command.command, binary_path.to_string_lossy());
        assert_eq!(command.args, vec!["--stdio"]);
        assert!(command.env.is_empty());

        fs::remove_file(&binary_path).expect("test binary file should be removed");
    }

    #[test]
    #[cfg(not(unix))]
    fn returns_cached_command_when_binary_file_exists() {
        let binary_path = unique_test_path("cached-binary-present");
        fs::write(&binary_path, b"not-an-executable").expect("test binary file should be created");

        let command = command_from_cache_if_present(binary_path.to_str().expect("utf-8 path"))
            .expect("cached binary should build a command")
            .expect("command should be returned when cache exists");

        assert_eq!(command.command, binary_path.to_string_lossy());
        assert_eq!(command.args, vec!["--stdio"]);
        assert!(command.env.is_empty());

        fs::remove_file(&binary_path).expect("test binary file should be removed");
    }

    #[test]
    fn returns_none_when_cached_binary_file_is_missing() {
        let binary_path = unique_test_path("cached-binary-missing");

        let command = command_from_cache_if_present(binary_path.to_str().expect("utf-8 path"))
            .expect("missing cache should not be an error");

        assert!(command.is_none());
    }

    #[test]
    #[cfg(unix)]
    fn resolves_cached_command_from_safe_relative_path_before_download() {
        let relative_path = format!(
            "target/test-cache-{}/tablegen-lsp",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system time should be after unix epoch")
                .as_nanos()
        );
        let binary_path = PathBuf::from(&relative_path);
        let binary_dir = binary_path
            .parent()
            .expect("test binary should have a parent directory");
        fs::create_dir_all(binary_dir).expect("test binary directory should be created");
        fs::write(&binary_path, b"#!/bin/sh\n").expect("test binary file should be created");
        let mut permissions = fs::metadata(&binary_path)
            .expect("test binary metadata should exist")
            .permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&binary_path, permissions)
            .expect("test binary should be made executable");

        let cached_path = cached_binary_path(&relative_path)
            .expect("safe relative cache path should be accepted");
        let command = command_from_cache_if_present(&cached_path)
            .expect("existing cached binary lookup should succeed")
            .expect("existing cached binary should resolve to a command");

        assert_eq!(command.command, relative_path);
        assert_eq!(command.args, vec!["--stdio"]);
        assert!(command.env.is_empty());

        fs::remove_file(&binary_path).expect("test binary file should be removed");
        fs::remove_dir_all(binary_dir).expect("test binary directory should be removed");
    }

    #[test]
    fn builds_linux_download_request() {
        let request = download_request(zed::Os::Linux, zed::Architecture::X8664)
            .expect("linux download request should exist");

        assert_eq!(
            request.url,
            "https://github.com/yxh139270/tablegen-zed-ext/releases/download/tablegen-lsp-v0.1.0/tablegen-lsp-linux-x86_64.gz"
        );
        assert_eq!(request.path, "tablegen-lsp/linux-x86_64/tablegen-lsp");
        assert_eq!(request.file_type, zed::DownloadedFileType::Gzip);
    }

    #[test]
    fn formats_download_errors_clearly() {
        let error = format_download_error(
            "https://example.com/tablegen-lsp.gz",
            "tablegen-lsp/linux-x86_64/tablegen-lsp",
            "network timeout",
        );

        assert_eq!(
            error,
            "failed to download tablegen-lsp from https://example.com/tablegen-lsp.gz: network timeout"
        );
    }
}
