//! Binary encoding primitives shared by Necrosis WebAssembly targets.

/// Emit a function type with i64 parameters and results.
pub fn signature(bytes: &mut Vec<u8>, parameters: usize, results: usize) {
    bytes.push(0x60);
    unsigned(bytes, parameters);
    bytes.resize(bytes.len() + parameters, 0x7e);
    unsigned(bytes, results);
    bytes.resize(bytes.len() + results, 0x7e);
}

pub fn section(module: &mut Vec<u8>, tag: u8, bytes: &[u8]) {
    module.push(tag);
    unsigned(module, bytes.len());
    module.extend_from_slice(bytes);
}

pub fn unsigned(bytes: &mut Vec<u8>, mut value: usize) {
    while value >= 0x80 {
        bytes.push((value.to_le_bytes()[0] & 0x7f) | 0x80);
        value >>= 7;
    }
    bytes.push(value.to_le_bytes()[0]);
}

pub fn signed(bytes: &mut Vec<u8>, mut value: i64) {
    loop {
        let digit = value.to_le_bytes()[0] & 0x7f;
        value >>= 7;
        if (value == 0 && digit & 0x40 == 0) || (value == -1 && digit & 0x40 != 0) {
            bytes.push(digit);
            break;
        }
        bytes.push(digit | 0x80);
    }
}
