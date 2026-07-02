use tablegen_lsp::index::{index_workspace, SymbolKind};

#[test]
fn indexes_def_class_and_multiclass_symbols() {
    let root = std::env::current_dir().expect("current dir").join("tests/fixtures");
    let index = index_workspace(&root).expect("index builds");

    let my_op = index.get("My_Op").expect("def exists");
    assert_eq!(my_op[0].kind, SymbolKind::Def);

    let my_dialect = index.get("MyDialect").expect("class exists");
    assert_eq!(my_dialect[0].kind, SymbolKind::Class);

    let my_binary = index.get("MyBinaryOp").expect("multiclass exists");
    assert_eq!(my_binary[0].kind, SymbolKind::Multiclass);
}
