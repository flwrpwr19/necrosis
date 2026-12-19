//! Runtime helpers for packed UTF-8 strings (byte length in the high half).

use necrosis_ir::Scalar;
use necrosis_wasm::{signature, signed, unsigned};

pub(super) const PAGE_BYTES: usize = 65_536;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Feature {
    Concat,
    Trim,
    Slice,
    Input,
    Vector,
}

#[derive(Clone, Copy)]
pub(super) struct Runtime {
    pub concat: Option<usize>,
    pub equal: usize,
    pub vector: Option<usize>,
    pub trim: Option<usize>,
    pub slice: Option<usize>,
    pub entry: Option<usize>,
    allocator: Option<usize>,
}

impl Runtime {
    pub fn new(first: usize, features: &std::collections::BTreeSet<Feature>) -> Option<Self> {
        let concatenates = features.contains(&Feature::Concat);
        let trims = features.contains(&Feature::Trim);
        let slices = features.contains(&Feature::Slice);
        let input = features.contains(&Feature::Input);
        let vectors = features.contains(&Feature::Vector);
        let allocates = concatenates || vectors;
        let trim_index = first + 1 + usize::from(concatenates);
        let slice_index = trim_index + 2 * usize::from(trims);
        let vector_index = slice_index + usize::from(slices);
        let allocator_index = vector_index + 4 * usize::from(vectors);
        (!features.is_empty()).then(|| Self {
            equal: first,
            concat: concatenates.then_some(first + 1),
            trim: trims.then_some(trim_index),
            slice: slices.then_some(slice_index),
            vector: vectors.then_some(vector_index),
            allocator: allocates.then_some(allocator_index),
            entry: (allocates || input).then_some(allocator_index + usize::from(allocates)),
        })
    }

    pub fn function_count(self) -> usize {
        1 + usize::from(self.concat.is_some())
            + 2 * usize::from(self.trim.is_some())
            + usize::from(self.slice.is_some())
            + 4 * usize::from(self.vector.is_some())
            + usize::from(self.allocator.is_some())
            + usize::from(self.entry.is_some())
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
        unsigned(declarations, self.equal);
        append_body(code, equal_body());
        if let Some(concat) = self.concat {
            signature(types, 2, 1);
            unsigned(declarations, concat);
            append_body(
                code,
                &concat_body(self.allocator.expect("string allocator")),
            );
        }
        if let Some(trim) = self.trim {
            signature(types, 1, 1);
            signature(types, 1, 1);
            unsigned(declarations, trim);
            unsigned(declarations, trim + 1);
            append_body(code, &trim_body(trim + 1));
            append_body(code, &whitespace_body());
        }
        if let Some(slice) = self.slice {
            signature(types, 3, 1);
            unsigned(declarations, slice);
            append_body(code, &slice_body());
        }
        if let Some(vector) = self.vector {
            let allocator = self.allocator.expect("vector allocator");
            let helpers = super::vectors::bodies(allocator);
            for (offset, (parameters, results, body)) in helpers.into_iter().enumerate() {
                signature(types, parameters, results);
                unsigned(declarations, vector + offset);
                append_body(code, &body);
            }
        }
        if let Some(allocator) = self.allocator {
            signature(types, 1, 1);
            unsigned(declarations, allocator);
            append_body(code, &allocate_body());
        }
        if let Some(entry) = self.entry {
            signature(
                types,
                main.parameters,
                usize::from(main.return_type.is_some()),
            );
            unsigned(declarations, entry);
            append_body(
                code,
                &entry_body(
                    &main.locals[..main.parameters],
                    main_index,
                    static_end,
                    self.allocator.is_some(),
                ),
            );
        }
    }
}

fn entry_body(
    parameters: &[Scalar],
    main_index: usize,
    static_end: usize,
    concatenates: bool,
) -> Vec<u8> {
    let mut body = vec![1, 2, 0x7e]; // i64 locals for the current input end and arena base.
    let end = parameters.len();
    let arena = end + 1;
    let static_end = i64::try_from(static_end).expect("string pool fits memory32");
    body.push(0x42);
    signed(&mut body, static_end);
    indexed(&mut body, 0x21, arena);
    for (index, ty) in parameters.iter().enumerate() {
        if *ty != Scalar::Str {
            continue;
        }
        indexed(&mut body, 0x20, index);
        body.extend([0xa7, 0xad, 0x42]); // offset = zero-extended low half.
        signed(&mut body, static_end);
        body.extend([0x54, 0x04, 0x40, 0x00, 0x0b]); // Offset must follow literal data.
        indexed(&mut body, 0x20, index);
        body.extend([0xa7, 0xad]);
        indexed(&mut body, 0x20, index);
        body.extend([0x42, 32, 0x88, 0x7c]); // end = offset + length.
        indexed(&mut body, 0x22, end);
        body.push(0x42);
        signed(&mut body, i64::from(u32::MAX));
        body.push(0x56); // Reject ranges whose end cannot be packed into memory32.
        indexed(&mut body, 0x20, end);
        body.extend([0x3f, 0, 0xad, 0x42, 16, 0x86, 0x56, 0x72]); // Or past memory.size.
        body.extend([0x04, 0x40, 0x00, 0x0b]);
        indexed(&mut body, 0x20, end);
        indexed(&mut body, 0x20, arena);
        indexed(&mut body, 0x20, end);
        indexed(&mut body, 0x20, arena);
        body.extend([0x56, 0x1b]); // max(end, arena)
        indexed(&mut body, 0x21, arena);
    }
    if concatenates {
        indexed(&mut body, 0x20, arena);
        body.extend([0x24, 0]); // Reset the arena after the last input.
    }
    for parameter in 0..parameters.len() {
        indexed(&mut body, 0x20, parameter);
    }
    indexed(&mut body, 0x10, main_index);
    body.push(0x0b);
    body
}

fn indexed(bytes: &mut Vec<u8>, opcode: u8, index: usize) {
    bytes.push(opcode);
    unsigned(bytes, index);
}

pub(super) fn append_body(code: &mut Vec<u8>, body: &[u8]) {
    unsigned(code, body.len());
    code.extend_from_slice(body);
}

fn allocate_body() -> Vec<u8> {
    // i64 locals: 1 start, 2 end. i32 local 3: additional pages.
    let mut body = vec![
        2, 2, 0x7e, 1, 0x7f, 0x20, 0, 0x23, 0, 0x22, 1, 0x7c, 0x22, 2,
        0x42, // end = arena + size
    ];
    signed(&mut body, i64::from(u32::MAX));
    body.extend([0x56, 0x04, 0x40, 0x00, 0x0b, 0x20, 2, 0x42]); // Check memory32 range.
    signed(
        &mut body,
        i64::try_from(PAGE_BYTES - 1).expect("page size fits i64"),
    );
    body.extend([
        0x7c, 0x42, 16, 0x88, 0xa7, // ceil(end / 65536)
        0x3f, 0, 0x6b, 0x22, 3, 0x41, 0, 0x4a, // delta = needed - memory.size; delta > 0
        0x04, 0x40, 0x20, 3, 0x40, 0, 0x41, 0x7f, 0x46, // memory.grow(delta) == -1
        0x04, 0x40, 0x00, 0x0b, 0x0b, 0x20, 2, 0x24, 0, 0x20, 1,
        0x0b, // arena = end; return start.
    ]);
    body
}

fn concat_body(allocator: usize) -> Vec<u8> {
    // i64 locals: 2 left length, 3 joined length, 4 start.
    let mut body = vec![
        1, 3, 0x7e, 0x20, 0, 0x42, 32, 0x88, 0x22, 2, // left_len = left >> 32
        0x20, 1, 0x42, 32, 0x88, 0x7c, 0x22, 3, // total = left_len + right_len
    ];
    indexed(&mut body, 0x10, allocator);
    body.extend([0x22, 4, 0xa7, 0x20, 0, 0xa7, 0x20, 2, 0xa7, 0xfc, 10, 0, 0]); // Copy left.
    body.extend([0x20, 4, 0xa7, 0x20, 2, 0xa7, 0x6a]); // Right destination = start + left_len.
    body.extend([0x20, 1, 0xa7, 0x20, 3, 0x20, 2, 0x7d, 0xa7, 0xfc, 10, 0, 0]); // Copy right.
    body.extend([0x20, 3, 0x42, 32, 0x86, 0x20, 4, 0x84, 0x0b]); // Pack (total, start).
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

fn trim_body(whitespace: usize) -> Vec<u8> {
    // i32 locals: 1 start offset, 2 end offset, 3 cursor or matched width.
    let mut body = vec![
        1, 3, 0x7f, 0x20, 0, 0xa7, 0x22, 1, // Start = packed offset.
        0x20, 0, 0x42, 32, 0x88, 0xa7, 0x6a, 0x21, 2, // End = start + length.
        0x02, 0x40, 0x03, 0x40, // Trim the front.
        0x20, 1, 0x20, 2, 0x46, 0x0d, 1, // Stop at end.
        0x20, 1, 0xad, 0x10, // width = whitespace(start)
    ];
    unsigned(&mut body, whitespace);
    body.extend([
        0xa7, 0x22, 3, 0x45, 0x0d, 1, // Stop at a non-whitespace scalar.
        0x20, 1, 0x20, 3, 0x6a, 0x21, 1, 0x0c, 0, 0x0b, 0x0b, // start += width
        0x02, 0x40, 0x03, 0x40, // Trim the back.
        0x20, 1, 0x20, 2, 0x46, 0x0d, 1, // Stop if empty.
        0x20, 2, 0x21, 3, 0x03, 0x40, // Scan backwards to the scalar's first byte.
        0x20, 3, 0x41, 1, 0x6b, 0x22, 3, 0x2d, 0, 0, // Read byte at --cursor.
        0x41, 0xc0, 0x01, 0x71, 0x41, 0x80, 0x01, 0x46, 0x0d, 0, 0x0b, // Skip 10xxxxxx.
        0x20, 3, 0xad, 0x10, // whitespace(cursor)
    ]);
    unsigned(&mut body, whitespace);
    body.extend([
        0x50, 0x0d, 1, // Stop at a non-whitespace scalar.
        0x20, 3, 0x21, 2, 0x0c, 0, 0x0b, 0x0b, // end = cursor
        0x20, 2, 0x20, 1, 0x6b, 0xad, 0x42, 32, 0x86, // (end - start) << 32
        0x20, 1, 0xad, 0x84, 0x0b, // Pack the remaining byte range.
    ]);
    body
}

fn whitespace_body() -> Vec<u8> {
    // Input points to the start of a validated UTF-8 scalar. Compare its lead
    // byte first so the suffix loads only happen for a scalar of that width.
    const WHITESPACE: &[u32] = include!(concat!(env!("OUT_DIR"), "/unicode_whitespace.rs"));
    let mut prefixes = std::collections::BTreeMap::<u8, Vec<Vec<u8>>>::new();
    for &code in WHITESPACE {
        let mut buffer = [0; 4];
        let bytes = char::from_u32(code)
            .expect("Unicode whitespace")
            .encode_utf8(&mut buffer)
            .as_bytes();
        prefixes
            .entry(bytes[0])
            .or_default()
            .push(bytes[1..].to_vec());
    }
    let mut body = vec![1, 1, 0x7f, 0x20, 0, 0xa7, 0x2d, 0, 0, 0x21, 1]; // Cache lead byte.
    for (lead, suffixes) in prefixes {
        body.extend([0x20, 1, 0x41]);
        signed(&mut body, i64::from(lead));
        body.extend([0x46, 0x04, 0x40]); // if lead == expected
        for suffix in suffixes {
            for (index, byte) in suffix.iter().enumerate() {
                body.extend([0x20, 0, 0xa7, 0x2d, 0]); // Load the next unsigned byte.
                unsigned(&mut body, index + 1);
                body.push(0x41);
                signed(&mut body, i64::from(*byte));
                body.push(0x46);
                if index != 0 {
                    body.push(0x71); // Combine results with i32.and.
                }
            }
            if !suffix.is_empty() {
                body.extend([0x04, 0x40]);
            }
            body.push(0x42);
            signed(
                &mut body,
                i64::try_from(suffix.len() + 1).expect("UTF-8 width"),
            );
            body.push(0x0f); // Return the matched scalar's width.
            if !suffix.is_empty() {
                body.push(0x0b);
            }
        }
        body.push(0x0b);
    }
    body.extend([0x42, 0, 0x0b]); // No whitespace match.
    body
}

// i64 -1 is None. No valid packed byte range can have that bit pattern.
fn slice_body() -> Vec<u8> {
    // Params: packed string, start, end. Locals: i64 length, i32 base.
    let mut body = vec![
        2, 1, 0x7e, 1, 0x7f, 0x20, 0, 0x42, 32, 0x88, 0x21, 3, // length
        0x20, 0, 0xa7, 0x21, 4, // base
        0x20, 1, 0x20, 2, 0x56, // unsigned start > end
        0x20, 2, 0x20, 3, 0x56, 0x72, // OR unsigned end > length (includes negative offsets)
        0x04, 0x40, 0x42, 0x7f, 0x0f, 0x0b, // Return None.
    ];
    for index in [1, 2] {
        body.extend([
            0x20, index, 0x20, 3, 0x54, 0x04, 0x40, // Only inspect bytes strictly before end.
            0x20, 4, 0x20, index, 0xa7, 0x6a, 0x2d, 0, 0, 0x41, 0xc0, 0x01, 0x71, 0x41, 0x80, 0x01,
            0x46, // Continuation byte?
            0x04, 0x40, 0x42, 0x7f, 0x0f, 0x0b, 0x0b,
        ]);
    }
    body.extend([
        0x20, 2, 0x20, 1, 0x7d, 0x42, 32, 0x86, // (end - start) << 32
        0x20, 4, 0x20, 1, 0xa7, 0x6a, 0xad, 0x84, 0x0b, // Pack with base + start.
    ]);
    body
}
