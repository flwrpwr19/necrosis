# Negative syntax fixtures

Each `.nc` file isolates a syntax error. Add the source here, then register it with `bad_tome!` in [the parser tests](../../parser.rs). Give the expected half-open UTF-8 byte range for the offending token, or an empty range at EOF if the source ends before a required token. The helper asserts that the fixture produces exactly one `E003` lesion at that range.

Run `cargo test -p necrosis_syntax --test parser` from the repository root. Use a dedicated test when a case needs to assert multiple lesions, lexer codes, or the AST recovered after an error.
