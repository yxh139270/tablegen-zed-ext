use tablegen_lsp::goto_definition::find_definition;
use tablegen_lsp::index::index_workspace;

#[test]
fn finds_definition_for_known_symbol_name() {
    let root = std::env::current_dir().expect("current dir").join("tests/fixtures");
    let index = index_workspace(&root).expect("index builds");

    let definition = find_definition(&index, "MyDialect").expect("definition exists");
    assert!(definition.path.ends_with("defs.td"));
    assert_eq!(definition.line, 0);
}
