//! Runtime helpers for packed UTF-8 strings (byte length in the high half).

use necrosis_wasm::{signature, signed, unsigned};

pub(super) const PAGE_BYTES: usize = 65_536;

#[derive(Clone, Copy)]
pub(super) struct Runtime {
    pub concat: usize,
    pub equal: usize,
    pub entry: usize,
}

impl Runtime {
    pub const FUNCTION_COUNT: usize = 3;

    pub fn new(first: usize) -> Self {
        Self {
            concat: first,
            equal: first + 1,
            entry: first + 2,
        }
    }

    pub fn encode(
        self,
        types: &mut Vec<u8>,
        declarations: &mut Vec<u8>,
        code: &mut Vec<u8>,
        main: &necrosis_ir::Function,
        main_index: usize,
        static_end: usize,
    ) {
        signature(types, 2, 1);
        signature(types, 2, 1);
        signature(
            types,
            main.parameters,
            usize::from(main.return_type.is_some()),
        );
        for index in [self.concat, self.equal, self.entry] {
            unsigned(declarations, index);
        }
        append_body(code, &concat_body());
        append_body(code, equal_body());

        let mut body = vec![0, 0x42]; // No locals. Reset the arena before each host call.
        signed(
            &mut body,
            i64::try_from(static_end).expect("string pool fits memory32"),
        );
        body.extend([0x24, 0]); // global.set 0
        for parameter in 0..main.parameters {
            body.push(0x20);
            unsigned(&mut body, parameter);
        }
        body.push(0x10);
        unsigned(&mut body, main_index);
        body.push(0x0b);
        append_body(code, &body);
    }
}

pub(super) fn append_body(code: &mut Vec<u8>, body: &[u8]) {
    unsigned(code, body.len());
    code.extend_from_slice(body);
}

fn concat_body() -> Vec<u8> {
    // i64 locals: 2 left length, 3 joined length, 4 start, 5 end.
    // i32 local 6 is the additional page count, which may be negative.
    let mut body = vec![
        2, 4, 0x7e, 1, 0x7f, // Local declarations.
        0x20, 0, 0x42, 32, 0x88, 0x22, 2, // left_len = left >> 32
        0x20, 1, 0x42, 32, 0x88, 0x7c, 0x22, 3, // total = left_len + right_len
        0x23, 0, 0x22, 4, 0x7c, 0x22, 5, // start = arena; end = start + total
        0x42,
    ];
    signed(&mut body, i64::from(u32::MAX));
    body.extend([
        0x56, 0x04, 0x40, 0x00, 0x0b, // Trap if end exceeds the packed offset range.
        0x20, 5, 0x42,
    ]);
    signed(
        &mut body,
        i64::try_from(PAGE_BYTES - 1).expect("page size fits i64"),
    );
    body.extend([
        0x7c, 0x42, 16, 0x88, 0xa7, // ceil(end / 65536)
        0x3f, 0, 0x6b, 0x22, 6, 0x41, 0, 0x4a, // delta = needed - memory.size; delta > 0
        0x04, 0x40, 0x20, 6, 0x40, 0, 0x41, 0x7f, 0x46, // memory.grow(delta) == -1
        0x04, 0x40, 0x00, 0x0b, 0x0b, 0x20, 4, 0xa7, 0x20, 0, 0xa7, 0x20, 2,
        0xa7, // Copy left to start.
        0xfc, 10, 0, 0, 0x20, 4, 0xa7, 0x20, 2, 0xa7,
        0x6a, // Right destination = start + left_len.
        0x20, 1, 0xa7, 0x20, 3, 0x20, 2, 0x7d, 0xa7, // Right offset and length.
        0xfc, 10, 0, 0, 0x20, 5, 0x24, 0, // arena = end
        0x20, 3, 0x42, 32, 0x86, 0x20, 4, 0x84, 0x0b, // Pack (total, start).
    ]);
    body
}

fn equal_body() -> &'static [u8] {
    &[
        1, 2, 0x7f, // i32 locals: 2 byte length, 3 byte index.
        0x20, 0, 0x20, 1, 0x51, 0x04, 0x40, 0x42, 1, 0x0f, 0x0b, // Same range.
        0x20, 0, 0x42, 32, 0x88, 0xa7, 0x22, 2, // left length
        0x20, 1, 0x42, 32, 0x88, 0xa7, 0x47, 0x04, 0x40, // Compare right length.
        0x42, 0, 0x0f, 0x0b, // Return false for different lengths.
        0x02, 0x40, 0x03, 0x40, // Block and byte loop.
        0x20, 3, 0x20, 2, 0x46, 0x0d, 1, // End of both strings.
        0x20, 0, 0xa7, 0x20, 3, 0x6a, 0x2d, 0, 0, // Load left byte.
        0x20, 1, 0xa7, 0x20, 3, 0x6a, 0x2d, 0, 0, // Load right byte.
        0x47, 0x04, 0x40, 0x42, 0, 0x0f, 0x0b, // Return false on mismatch.
        0x20, 3, 0x41, 1, 0x6a, 0x21, 3, 0x0c, 0, // Advance to next byte.
        0x0b, 0x0b, 0x42, 1, 0x0b, // Return true.
    ]
}
