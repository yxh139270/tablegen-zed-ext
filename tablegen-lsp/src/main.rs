use anyhow::Result;
use lsp_server::{Connection, ExtractError, Message, Request, RequestId, Response};
use lsp_types::{
    request::GotoDefinition, GotoDefinitionResponse, OneOf, ServerCapabilities,
    TextDocumentSyncCapability, TextDocumentSyncKind,
};

use tablegen_lsp::goto_definition::definition_for_position;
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
    let index = index_workspace(&root)?;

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
            let result = definition_for_position(index, &uri, position).map(GotoDefinitionResponse::Scalar);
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

    params
        .workspace_folders
        .as_ref()?
        .first()?
        .uri
        .to_file_path()
        .ok()
}
