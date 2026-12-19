use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // The C runtime uses the Rust toolchain's Unicode data without a locale.
    let mut space = String::new();
    let mut space_rust = String::from("&[");
    let mut uppercase = String::new();
    let mut max_bytes = 0;
    for character in (0..=u32::from(char::MAX)).filter_map(char::from_u32) {
        let code = u32::from(character);
        if character.is_whitespace() {
            writeln!(space, "    0x{code:x},").unwrap();
            write!(space_rust, "0x{code:x},").unwrap();
        }
        let mut mapped = character.to_uppercase();
        let first = mapped.next().expect("uppercase mappings are nonempty");
        if first == character && mapped.clone().next().is_none() {
            continue;
        }
        let mut bytes = String::from(first);
        bytes.extend(mapped);
        max_bytes = max_bytes.max(bytes.len());
        let length = u8::try_from(bytes.len()).expect("uppercase mapping length fits in a byte");
        write!(uppercase, "    {{0x{code:x}, {length}, {{").unwrap();
        for byte in bytes.bytes() {
            write!(uppercase, "0x{byte:x},").unwrap();
        }
        uppercase.push_str("}},\n");
    }
    let source = format!(
        "static const uint32_t whitespace_table[] = {{\n{space}}};\n\
         struct UppercaseMapping {{ uint32_t code; uint8_t length; unsigned char bytes[{max_bytes}]; }};\n\
         static const struct UppercaseMapping uppercase_table[] = {{\n{uppercase}}};\n"
    );
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo build output directory"));
    fs::write(output.join("unicode.c"), source).expect("write Unicode runtime tables");
    space_rust.push(']');
    fs::write(output.join("unicode_whitespace.rs"), space_rust)
        .expect("write Wasm whitespace table");
}
