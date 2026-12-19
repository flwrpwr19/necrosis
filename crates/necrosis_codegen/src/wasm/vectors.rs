//! Arena-backed integer vectors. The stable header stores length, capacity and
//! data pointer as three i64 values, so growth preserves references to it.

use necrosis_ir::Intrinsic;
use necrosis_wasm::unsigned;

pub(super) fn offset(intrinsic: Intrinsic) -> usize {
    match intrinsic {
        Intrinsic::VecNew => 0,
        Intrinsic::VecPush => 1,
        Intrinsic::Len => 2,
        Intrinsic::Index => 3,
        _ => unreachable!("integer vector runtime intrinsic"),
    }
}

pub(super) fn bodies(allocator: usize) -> [(usize, usize, Vec<u8>); 4] {
    [
        (0, 1, new_body(allocator)),
        (2, 0, push_body(allocator)),
        (1, 1, vec![0, 0x20, 0, 0xa7, 0x29, 3, 0, 0x0b]), // Load header length.
        (2, 1, index_body()),
    ]
}

fn new_body(allocator: usize) -> Vec<u8> {
    let mut body = vec![1, 1, 0x7e, 0x42, 24, 0x10]; // One i64 local, allocate header.
    unsigned(&mut body, allocator);
    // Retained pages can contain data from a previous invocation.
    body.extend([0x22, 0, 0xa7, 0x42, 0, 0x37, 3, 0]); // length = 0
    body.extend([0x20, 0, 0xa7, 0x42, 0, 0x37, 3, 8]); // capacity = 0
    body.extend([0x20, 0, 0xa7, 0x42, 0, 0x37, 3, 16]); // data = 0
    body.extend([0x20, 0, 0x0b]);
    body
}

fn push_body(allocator: usize) -> Vec<u8> {
    // Params: header, value. i64 locals: 2 length, 3 capacity, 4 new pointer.
    let mut body = vec![
        1, 3, 0x7e, 0x20, 0, 0xa7, 0x29, 3, 0, 0x22, 2, // length
        0x20, 0, 0xa7, 0x29, 3, 8, 0x22, 3, 0x51, 0x04, 0x40, // if length == capacity
        0x42, 4, 0x20, 3, 0x42, 1, 0x86, 0x20, 3, 0x50, 0x1b, 0x22, 3, // cap ? cap*2 : 4
        0x42, 3, 0x86, 0x10, // Allocate capacity * 8.
    ];
    unsigned(&mut body, allocator);
    body.extend([0x22, 4, 0xa7, 0x20, 0, 0xa7, 0x29, 3, 16, 0xa7]); // Dest and old data.
    body.extend([0x20, 2, 0xa7, 0x41, 3, 0x74, 0xfc, 10, 0, 0]); // Copy length * 8.
    body.extend([0x20, 0, 0xa7, 0x20, 3, 0x37, 3, 8]); // header.capacity = capacity
    body.extend([0x20, 0, 0xa7, 0x20, 4, 0x37, 3, 16, 0x0b]); // header.data = new pointer
    body.extend([
        0x20, 0, 0xa7, 0x29, 3, 16, 0xa7, 0x20, 2, 0xa7, 0x41, 3, 0x74, 0x6a,
    ]);
    body.extend([0x20, 1, 0x37, 3, 0]); // data[length] = value
    body.extend([0x20, 0, 0xa7, 0x20, 2, 0x42, 1, 0x7c, 0x37, 3, 0, 0x0b]); // length += 1
    body
}

fn index_body() -> Vec<u8> {
    vec![
        0, 0x20, 1, 0x20, 0, 0xa7, 0x29, 3, 0, 0x5a, // unsigned index >= length
        0x04, 0x40, 0x00, 0x0b, // Trap for either bound.
        0x20, 0, 0xa7, 0x29, 3, 16, 0xa7, 0x20, 1, 0xa7, 0x41, 3, 0x74, 0x6a, 0x29, 3, 0,
        0x0b, // Load data[index].
    ]
}
