use std::sync::Arc;

use necrosis_diags::FileId;
use necrosis_resolve::query::Database;

#[test]
fn editing_one_file_only_recomputes_its_queries() {
    let mut db = Database::default();
    let a = FileId(0);
    let b = FileId(1);

    db.set_source(a, "expose rite a() {}");
    db.set_source(b, "graft a as imported; rite old() {}");

    let parse_a = db.parse(a).unwrap();
    let parse_b = db.parse(b).unwrap();
    let symbols_a = db.symbols(a).unwrap();
    let symbols_b = db.symbols(b).unwrap();
    let graph = db.tome_graph();
    let before = db.stats();

    assert_eq!(before.parses, 2);
    assert_eq!(before.symbol_tables, 2);
    assert_eq!(before.import_lists, 2);
    assert_eq!(before.graphs, 1);
    assert!(symbols_a[0].exported);
    assert_eq!(graph.imports(b)[0].path, ["a"]);
    assert_eq!(graph.imports(b)[0].alias.as_deref(), Some("imported"));

    db.set_source(b, "graft a as imported; rite old() {}");
    assert!(Arc::ptr_eq(&graph, &db.tome_graph()));
    assert_eq!(before, db.stats());

    db.set_source(b, "expose graft a as alias; rite new() {}");
    assert!(Arc::ptr_eq(&parse_a, &db.parse(a).unwrap()));
    assert!(Arc::ptr_eq(&symbols_a, &db.symbols(a).unwrap()));
    assert!(!Arc::ptr_eq(&parse_b, &db.parse(b).unwrap()));
    let new_symbols_b = db.symbols(b).unwrap();
    assert_eq!(symbols_b[0].name, "old");
    assert_eq!(new_symbols_b[0].name, "new");

    let new_graph = db.tome_graph();
    assert_eq!(new_graph.imports(b)[0].alias.as_deref(), Some("alias"));
    assert!(new_graph.imports(b)[0].reexported);
    assert_eq!(graph.imports(b)[0].alias.as_deref(), Some("imported"));
    let after = db.stats();
    assert_eq!(after.parses, before.parses + 1);
    assert_eq!(after.symbol_tables, before.symbol_tables + 1);
    assert_eq!(after.import_lists, before.import_lists + 1);
    assert_eq!(after.graphs, before.graphs + 1);
}

#[test]
fn adding_and_removing_sources_updates_the_graph() {
    let mut db = Database::default();
    let a = FileId(0);
    let b = FileId(1);

    assert_eq!(db.tome_graph().files().count(), 0);
    assert!(db.parse(a).is_none());
    assert!(!db.remove_source(a));

    db.set_source(b, "graft std::io;");
    db.set_source(a, "");
    assert_eq!(db.tome_graph().files().collect::<Vec<_>>(), [a, b]);
    assert!(db.remove_source(b));
    assert!(db.symbols(b).is_none());
    let graph = db.tome_graph();
    assert_eq!(graph.files().collect::<Vec<_>>(), [a]);
    assert!(graph.imports(b).is_empty());
}
