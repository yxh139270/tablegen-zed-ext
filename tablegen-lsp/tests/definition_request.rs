use lsp_types::{Position, Url};
use tablegen_lsp::goto_definition::definition_for_name;
use tablegen_lsp::goto_definition::definition_for_position;
use tablegen_lsp::goto_definition::symbol_for_position;
use tablegen_lsp::index::index_workspace;

#[test]
fn builds_lsp_location_for_known_symbol() {
    let root = std::env::current_dir().expect("current dir").join("tests/fixtures");
    let index = index_workspace(&root).expect("index builds");

    let location = definition_for_name(&index, "MyBinaryOp").expect("location exists");
    assert_eq!(location.range.start.line, 4);
    assert!(location.uri.as_str().contains("defs.td"));
}

#[test]
fn finds_definition_from_reference_position() {
    let root = std::env::current_dir().expect("current dir").join("tests/fixtures");
    let index = index_workspace(&root).expect("index builds");
    let uri = Url::from_file_path(root.join("refs.td")).expect("file url");

    let location = definition_for_position(&index, &uri, Position::new(0, 15)).expect("location exists");
    assert_eq!(location.range.start.line, 0);
    assert!(location.uri.as_str().contains("defs.td"));
}

#[test]
fn extracts_symbol_name_from_reference_position() {
    let root = std::env::current_dir().expect("current dir").join("tests/fixtures");
    let uri = Url::from_file_path(root.join("refs.td")).expect("file url");

    let symbol = symbol_for_position(&uri, Position::new(0, 15)).expect("symbol exists");
    assert_eq!(symbol, "MyDialect");
}
