// SHA-256 as FIPS 180-4 has it. A byte is an int from 0 to 255, and a word is an int
// from 0 to 4294967295.

graft std::collections::Vec;

fossil WORD: int = 4294967295;
/// The bytes of a block, and those at its end that have the length in bits.
fossil BLOCK: int = 64;
fossil LENGTH: int = 8;

/// Append the 32 bytes of the digest of `bytes[start..end]` to `out`.
expose rite digest(bytes: &Vec[int], start: int, end: int, out: &mut Vec[int]) {
    vessel constants = [1116352408, 1899447441, 3049323471, 3921009573, 961987163, 1508970993, 2453635748, 2870763221, 3624381080, 310598401, 607225278, 1426881987, 1925078388, 2162078206, 2614888103, 3248222580, 3835390401, 4022224774, 264347078, 604807628, 770255983, 1249150122, 1555081692, 1996064986, 2554220882, 2821834349, 2952996808, 3210313671, 3336571891, 3584528711, 113926993, 338241895, 666307205, 773529912, 1294757372, 1396182291, 1695183700, 1986661051, 2177026350, 2456956037, 2730485921, 2820302411, 3259730800, 3345764771, 3516065817, 3600352804, 4094571909, 275423344, 430227734, 506948616, 659060556, 883997877, 958139571, 1322822218, 1537002063, 1747873779, 1955562222, 2024104815, 2227730452, 2361852424, 2428436474, 2756734187, 3204031479, 3329325298];
    vessel initial = [1779033703, 3144134277, 1013904242, 2773480762, 1359893119, 2600822924, 528734635, 1541459225];
    vessel mut state = Vec::new();
    for i in 0..8 {
        state.push(initial[i]);
    }
    vessel mut schedule = Vec::new();
    for _ in 0..64 {
        schedule.push(0);
    }

    vessel mut at = start;
    while end - at >= BLOCK {
        compress(bytes, at, &constants, &mut schedule, &mut state);
        at = at + BLOCK;
    }

    // The rest, a one bit, zeros and the length fill one block or two.
    vessel mut last = Vec::new();
    for i in at..end {
        last.push(bytes[i]);
    }
    last.push(128);
    while last.len() % BLOCK != BLOCK - LENGTH {
        last.push(0);
    }
    vessel bits = (end - start) * 8;
    for i in 0..LENGTH {
        last.push(bits >> (LENGTH - 1 - i) * 8 & 255);
    }
    vessel mut done = 0;
    while done < last.len() {
        compress(&last, done, &constants, &mut schedule, &mut state);
        done = done + BLOCK;
    }

    for i in 0..8 {
        vessel word = state[i];
        out.push(word >> 24);
        out.push(word >> 16 & 255);
        out.push(word >> 8 & 255);
        out.push(word & 255);
    }
}

/// Turn a word to the right.
rite rotate(word: int, by: int) -> int {
    return (word >> by | word << 32 - by) & WORD;
}

/// Take the block at `at` into the state.
rite compress(bytes: &Vec[int], at: int, constants: &[int; 64], schedule: &mut Vec[int], state: &mut Vec[int]) {
    for i in 0..16 {
        vessel first = at + i * 4;
        schedule[i] = bytes[first] << 24 | bytes[first + 1] << 16 | bytes[first + 2] << 8 | bytes[first + 3];
    }
    for i in 16..64 {
        vessel early = schedule[i - 15];
        vessel late = schedule[i - 2];
        vessel low = rotate(early, 7) ^ rotate(early, 18) ^ early >> 3;
        vessel high = rotate(late, 17) ^ rotate(late, 19) ^ late >> 10;
        schedule[i] = schedule[i - 16] + low + schedule[i - 7] + high & WORD;
    }

    vessel mut a = state[0];
    vessel mut b = state[1];
    vessel mut c = state[2];
    vessel mut d = state[3];
    vessel mut e = state[4];
    vessel mut f = state[5];
    vessel mut g = state[6];
    vessel mut h = state[7];
    for i in 0..64 {
        vessel choice = e & f ^ (e ^ WORD) & g;
        vessel mixed = rotate(e, 6) ^ rotate(e, 11) ^ rotate(e, 25);
        vessel first = h + mixed + choice + constants[i] + schedule[i];
        vessel majority = a & b ^ a & c ^ b & c;
        vessel second = (rotate(a, 2) ^ rotate(a, 13) ^ rotate(a, 22)) + majority;
        h = g;
        g = f;
        f = e;
        e = d + first & WORD;
        d = c;
        c = b;
        b = a;
        a = first + second & WORD;
    }
    state[0] = state[0] + a & WORD;
    state[1] = state[1] + b & WORD;
    state[2] = state[2] + c & WORD;
    state[3] = state[3] + d & WORD;
    state[4] = state[4] + e & WORD;
    state[5] = state[5] + f & WORD;
    state[6] = state[6] + g & WORD;
    state[7] = state[7] + h & WORD;
}
