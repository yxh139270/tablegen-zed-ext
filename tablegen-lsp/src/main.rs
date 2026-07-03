use anyhow::Result;
use lsp_server::{Connection, ExtractError, Message, Request, RequestId, Response};
use lsp_types::{
    request::GotoDefinition, GotoDefinitionResponse, OneOf, ServerCapabilities,
    TextDocumentSyncCapability, TextDocumentSyncKind,
};
use std::fs::{create_dir_all, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use tablegen_lsp::goto_definition::{definition_for_position, symbol_for_position};
use tablegen_lsp::index::{index_workspace, SymbolIndex};

fn main() -> Result<()> {
    let (connection, io_threads) = Connection::stdio();
    let server_capabilities = serde_json::to_value(ServerCapabilities {
        definition_provider: Some(OneOf::Left(true)),
        text_document_sync: Some(TextDocumentSyncCapability::Kind(TextDocumentSyncKind::FULL)),
        ..ServerCapabilities::default()
    })?;

    let initialize_params = connection.initialize(server_capabilities)?;
    let params: lsp_types::InitializeParams = serde_json::from_value(initialize_params)?;
    let root = workspace_root(&params).unwrap_or(std::env::current_dir()?);
    log_line(format!("workspace_root={}", root.display()));
    let index = index_workspace(&root)?;
    log_line(format!("indexed_symbols={}", index.len()));

    for message in &connection.receiver {
        match message {
            Message::Request(request) => {
                if connection.handle_shutdown(&request)? {
                    break;
                }
                handle_request(&connection, &index, request.clone())?;
            }
            Message::Notification(_) | Message::Response(_) => {}
        }
    }

    io_threads.join()?;
    Ok(())
}

fn handle_request(connection: &Connection, index: &SymbolIndex, request: Request) -> Result<()> {
    match cast_request::<GotoDefinition>(request) {
        Ok((id, params)) => {
            let position = params.text_document_position_params.position;
            let uri = params.text_document_position_params.text_document.uri;
            let symbol = symbol_for_position(&uri, position);
            let result = definition_for_position(index, &uri, position).map(GotoDefinitionResponse::Scalar);
            let hit_location = result.as_ref().and_then(|response| match response {
                GotoDefinitionResponse::Scalar(location) => Some(location),
                _ => None,
            });
            let hit = hit_location.is_some();
            let hit_display = hit_location
                .map(|location| {
                    format!(
                        "{}:{}:{}",
                        location.uri,
                        location.range.start.line,
                        location.range.start.character
                    )
                })
                .unwrap_or_else(|| "none".to_string());
            log_line(format!(
                "definition uri={} position={}:{} symbol={} hit={} location={}",
                uri,
                position.line,
                position.character,
                symbol.as_deref().unwrap_or("<none>"),
                hit,
                hit_display,
            ));
            let response = Response::new_ok(id, serde_json::to_value(result)?);
            connection.sender.send(Message::Response(response))?;
        }
        Err(request) => {
            let response = Response::new_ok(request.id, serde_json::Value::Null);
            connection.sender.send(Message::Response(response))?;
        }
    }

    Ok(())
}

fn log_line(message: impl AsRef<str>) {
    let line = format!("[tablegen-lsp] {}", message.as_ref());
    eprintln!("{line}");

    let Some(home_dir) = std::env::var_os("HOME") else {
        return;
    };

    let path = log_file_path(Path::new(&home_dir));
    let Some(parent) = path.parent() else {
        return;
    };

    if create_dir_all(parent).is_err() {
        return;
    }

    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{line}");
    }
}

fn log_file_path(home_dir: &Path) -> PathBuf {
    home_dir.join(".cache/tablegen-lsp/tablegen-lsp.log")
}

fn cast_request<R>(request: Request) -> std::result::Result<(RequestId, R::Params), Request>
where
    R: lsp_types::request::Request,
    R::Params: serde::de::DeserializeOwned,
{
    match request.extract(R::METHOD) {
        Ok(value) => Ok(value),
        Err(ExtractError::MethodMismatch(request)) => Err(request),
        Err(ExtractError::JsonError { method: _, error }) => panic!("invalid request payload: {error}"),
    }
}

#[allow(deprecated)]
fn workspace_root(params: &lsp_types::InitializeParams) -> Option<std::path::PathBuf> {
    if let Some(uri) = &params.root_uri {
        return uri.to_file_path().ok();
    }

    if let Some(path) = &params.root_path {
        return Some(std::path::PathBuf::from(path));
    }

    params
        .workspace_folders
        .as_ref()?
        .first()?
        .uri
        .to_file_path()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::{log_file_path, workspace_root};

    #[allow(deprecated)]
    #[test]
    fn workspace_root_uses_root_path_when_uri_fields_are_missing() {
        let params = lsp_types::InitializeParams {
            root_path: Some("/tmp/tablegen-root".to_string()),
            ..lsp_types::InitializeParams::default()
        };

        assert_eq!(workspace_root(&params), Some(std::path::PathBuf::from("/tmp/tablegen-root")));
    }

    #[test]
    fn log_file_path_uses_cache_directory() {
        let home = std::path::Path::new("/tmp/test-home");

        assert_eq!(
            log_file_path(home),
            home.join(".cache/tablegen-lsp/tablegen-lsp.log")
        );
    }
}
