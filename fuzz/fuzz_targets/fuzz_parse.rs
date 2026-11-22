#![no_main]

use libfuzzer_sys::fuzz_target;
use necrosis_diags::FileId;
use necrosis_syntax::parse_tome;

fuzz_target!(|source: &[u8]| {
    // Lossy decoding keeps non-UTF-8 mutations in the parser's input domain.
    let source = String::from_utf8_lossy(source);
    let _ = parse_tome(FileId(0), &source);
});
