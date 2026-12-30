// Floats as text, and their remainder. A float travels as its bits.
//
// The text has at most 17 digits, which are enough to tell every float from the others. They
// are those of C's `%.17g`: rounded from the exact number, half to even, without zeros at
// the end. A NaN has no sign.

graft blocks;
graft lesions;
graft memory;
graft objects;
graft output;
graft powers;

fossil BYTES: int = 8;
fossil NEWLINE: int = 10;
fossil CLOSE: int = 41;
fossil PLUS: int = 43;
fossil MINUS: int = 45;
fossil POINT: int = 46;
fossil DIGIT: int = 48;
fossil EXPONENT: int = 101;
// Words with their first letter in the lowest byte.
fossil NAN: int = 7233902;
fossil INF: int = 6712937;

// The parts of a float. The least number is the bit of the sign, so taking it away or
// adding it changes only that bit.
fossil SIGN: int = -9223372036854775808;
fossil INFINITE: int = 9218868437227405312;
fossil SOME_NAN: int = 9221120237041090560;
fossil LARGEST: int = 9223372036854775807;
// The first bit of a mantissa, which only the least floats do not have.
fossil FIRST: int = 4503599627370496;
// What the exponent is larger by if the mantissa is a whole number.
fossil BIAS: int = 1075;
// The bits of a mantissa with its first bit.
fossil MANTISSA_BITS: int = 53;

/* ---------------------------------------------------------- the exact digits */

// A large whole number is in limbs of nine digits, each in eight bytes and the lowest first.
fossil LIMB: int = 1000000000;
fossil LIMB_DIGITS: int = 9;
// The highest powers of two and of five for one step: a limb times one of them, and what is
// carried, fit in a number.
fossil TWOS: int = 33;
fossil TWOS_FACTOR: int = 8589934592;
fossil FIVES: int = 14;
fossil FIVES_FACTOR: int = 6103515625;
// The most digits of a text, and the lowest number with one more.
fossil MOST_DIGITS: int = 17;
fossil TOO_MANY: int = 100000000000000000;

// The bytes of the block to work in, which is taken once and kept, and the place of a text in
// it. No float has more than 767 digits, so the limbs end before the text.
fossil WORK_SIZE: int = 1120;
fossil TEXT: int = 1024;

rite work() -> int {
    vessel state = memory::state();
    vessel known = memory::load(state, memory::FLOATS);
    if known != 0 {
        return known;
    }
    vessel block = blocks::necrosis_rt_block_take(WORK_SIZE);
    memory::store(state, memory::FLOATS, block);
    return block;
}

// Multiply the limbs from the first address to the second by a factor. The result is the
// address after the last one.
rite multiply(limbs: int, end: int, factor: int) -> int {
    vessel mut carry = 0;
    vessel mut at = limbs;
    while at < end {
        vessel product = memory::load(at, 0) * factor + carry;
        carry = product / LIMB;
        memory::store(at, 0, product - carry * LIMB);
        at = at + 8;
    }
    while carry != 0 {
        vessel rest = carry / LIMB;
        memory::store(at, 0, carry - rest * LIMB);
        carry = rest;
        at = at + 8;
    }
    return at;
}

rite power(base: int, exponent: int) -> int {
    vessel mut result = 1;
    for _ in 0..exponent {
        result = result * base;
    }
    return result;
}

// Two to a power from 0 to 63.
rite two_to(exponent: int) -> int {
    vessel mut result = 1;
    vessel mut left = exponent;
    if left >= 32 {
        result = 4294967296;
        left = left - 32;
    }
    if left >= 16 {
        result = result * 65536;
        left = left - 16;
    }
    if left >= 8 {
        result = result * 256;
        left = left - 8;
    }
    if left >= 4 {
        result = result * 16;
        left = left - 4;
    }
    if left >= 2 {
        result = result * 4;
        left = left - 2;
    }
    return result * (left + 1);
}

rite count_digits(number: int) -> int {
    vessel mut digits = 1;
    vessel mut limit = 10;
    while number >= limit {
        limit = limit * 10;
        digits = digits + 1;
    }
    return digits;
}

/* ------------------------------------------------------------------ writing */

// Write this many digits of a number, with a point after the first `before_point` of them if
// that is not zero. The result is the address after them.
rite write_digits(at: int, number: int, digits: int, before_point: int) -> int {
    vessel mut end = at + digits;
    if before_point != 0 {
        end = end + 1;
    }
    vessel mut place = end;
    vessel mut rest = number;
    vessel mut left = digits;
    while left > 0 {
        if left == before_point {
            place = place - 1;
            memory::store_byte(place, 0, POINT);
        }
        vessel next = rest / 10;
        place = place - 1;
        memory::store_byte(place, 0, DIGIT + rest - next * 10);
        rest = next;
        left = left - 1;
    }
    return end;
}

rite write_zeros(at: int, count: int) -> int {
    for i in 0..count {
        memory::store_byte(at, i, DIGIT);
    }
    return at + count;
}

// Write a number whose first digit has the place `first`: zero for the ones, and -1 for the
// one after the point.
rite write_number(at: int, number: int, digits: int, first: int) -> int {
    if first < -4 || first >= MOST_DIGITS {
        vessel mut before_point = 0;
        if digits > 1 {
            before_point = 1;
        }
        vessel mut next = write_digits(at, number, digits, before_point);
        vessel mut sign = PLUS;
        vessel mut size = first;
        if first < 0 {
            sign = MINUS;
            size = -first;
        }
        memory::store_byte(next, 0, EXPONENT);
        memory::store_byte(next, 1, sign);
        // There are at least two digits.
        vessel mut length = 2;
        if size >= 100 {
            length = 3;
        }
        return write_digits(next + 2, size, length, 0);
    } else if first < 0 {
        vessel start = write_zeros(at, 1 - first);
        memory::store_byte(at, 1, POINT);
        return write_digits(start, number, digits, 0);
    } else if digits <= first + 1 {
        return write_zeros(write_digits(at, number, digits, 0), first + 1 - digits);
    }
    return write_digits(at, number, digits, first + 1);
}

/* ------------------------------------------------------ with a table of powers */

// The places of one unit and of ten in the product below.
fossil UNIT: int = 8;
fossil TEN: int = 80;
// How far the product can be too low, in units of its middle part.
fossil ERROR: int = 4;

// Whether a number without a sign is below another one.
rite is_below(left: int, right: int) -> bool {
    return left + SIGN < right + SIGN;
}

// Write a mantissa with its first bit, times two to the power of an exponent. If the table of
// powers cannot tell how to round, this writes nothing and gives zero.
rite write_with_powers(at: int, mantissa: int, exponent: int) -> int {
    // The place of the first digit, or one less. 78913 / 262144 is the logarithm of two to the
    // base ten, and the rest keeps the number above zero, where a division rounds down.
    vessel mut first = ((exponent + MANTISSA_BITS - 1) * 78913 + 104857600) / 262144 - 400;
    // Ten to this power makes a whole number of 17 or 18 digits of the float. It is an entry of
    // the table times ten to a power below 27, whose fives become a factor.
    vessel power = MOST_DIGITS - 1 - first;
    vessel step = (power + 297) / 27 - 11;
    vessel rest_power = power - step * 27;
    vessel mut shift = 189 + exponent + powers::exponent(step) + rest_power;
    // Without many fives there are 25 twos in the factor, so that the shift is always below 64.
    vessel mut fives = 33554432;
    vessel mut left = rest_power;
    if left >= 16 {
        fives = 152587890625;
        left = left - 16;
    } else {
        shift = shift - 25;
    }
    if left >= 8 {
        fives = fives * 390625;
        left = left - 8;
    }
    if left >= 4 {
        fives = fives * 625;
        left = left - 4;
    }
    if left >= 2 {
        fives = fives * 25;
        left = left - 2;
    }
    if left == 1 {
        fives = fives * 5;
    }
    // The float and the factor are exact in two parts of 64 bits. The shift gives the product
    // with the entry its point 61 bits after the start, so that its upper part has a sign bit
    // that is zero, and three bits after the point.
    vessel twos = two_to(shift);
    vessel wide = mantissa * 64;
    vessel lower = wide * fives;
    vessel upper = memory::high(wide, fives) * twos + memory::high(lower, twos);
    vessel lowest = lower * twos;
    vessel entry = powers::high(step);
    // Of the lower half of the product, nothing is calculated. It would add less than three units
    // to the middle part, and the bits that the entry does not have less than one.
    vessel middle = upper * entry;
    vessel mut head = memory::high(upper, entry);
    vessel more = middle + memory::high(upper, powers::low(step));
    if is_below(more, middle) {
        head = head + 1;
    }
    vessel tail = more + memory::high(lowest, entry);
    if is_below(tail, more) {
        head = head + 1;
    }

    vessel mut number = head / UNIT;
    vessel mut half = UNIT / 2;
    vessel mut rest = head - number * UNIT;
    if number >= TOO_MANY {
        number = head / TEN;
        half = TEN / 2;
        rest = head - number * TEN;
        first = first + 1;
    }
    // The float is not below the product, and by less than `ERROR` above it. If a half is in
    // there, both could round to different numbers.
    if rest == half && tail == 0 || rest == half - 1 && tail < 0 && tail >= -ERROR {
        return 0;
    }
    if rest >= half {
        number = number + 1;
        if number == TOO_MANY {
            return write_number(at, 1, 1, first + 1);
        }
    }
    return write_short(at, number, MOST_DIGITS, first);
}

// Write a number without the zeros at its end.
rite write_short(at: int, number: int, count: int, first: int) -> int {
    vessel mut head = number;
    vessel mut digits = count;
    while head % 10000 == 0 {
        head = head / 10000;
        digits = digits - 4;
    }
    while head % 10 == 0 {
        head = head / 10;
        digits = digits - 1;
    }
    return write_number(at, head, digits, first);
}

/* ------------------------------------------------------------- without a table */

// Write a mantissa that is not zero, times two to the power of an exponent.
rite write_exactly(at: int, mantissa: int, exponent: int) -> int {
    vessel limbs = work();
    memory::store(limbs, 0, mantissa);
    // One limb of any size becomes as many as it needs.
    vessel mut end = multiply(limbs, limbs + 8, 1);
    vessel mut left = exponent;
    while left >= TWOS {
        end = multiply(limbs, end, TWOS_FACTOR);
        left = left - TWOS;
    }
    if left > 0 {
        end = multiply(limbs, end, power(2, left));
    }
    // A half is five tenths: with fives instead of halves the digits are the same, and only
    // the point is elsewhere.
    while left <= -FIVES {
        end = multiply(limbs, end, FIVES_FACTOR);
        left = left + FIVES;
    }
    if left < 0 {
        end = multiply(limbs, end, power(5, -left));
    }

    // The first digits as a number. What comes after them only decides how to round.
    end = end - 8;
    vessel mut head = memory::load(end, 0);
    vessel mut digits = count_digits(head);
    vessel mut first = digits - 1 + (end - limbs) / 8 * LIMB_DIGITS;
    if exponent < 0 {
        first = first + exponent;
    }
    while digits <= MOST_DIGITS - LIMB_DIGITS && end > limbs {
        end = end - 8;
        head = head * LIMB + memory::load(end, 0);
        digits = digits + LIMB_DIGITS;
    }
    if end > limbs {
        end = end - 8;
        vessel limb = memory::load(end, 0);
        vessel unit = power(10, LIMB_DIGITS - MOST_DIGITS + digits);
        vessel more = limb / unit;
        head = head * (LIMB / unit) + more;
        digits = MOST_DIGITS;
        vessel rest = limb - more * unit;
        if rest * 2 > unit || rest * 2 == unit && (head % 2 == 1 || !is_zero(limbs, end)) {
            head = head + 1;
            if head == TOO_MANY {
                head = 1;
                digits = 1;
                first = first + 1;
            }
        }
    }
    return write_short(at, head, digits, first);
}

// Whether all limbs from the first address to the second are zero.
rite is_zero(limbs: int, end: int) -> bool {
    vessel mut at = limbs;
    while at < end {
        if memory::load(at, 0) != 0 {
            return false;
        }
        at = at + 8;
    }
    return true;
}

/// Write the text of a float, which has at most 24 bytes, and get their number.
expose rite write_float(bits: int, place: int) -> int {
    vessel mut at = place;
    vessel mut size = bits;
    if bits < 0 {
        size = bits - SIGN;
        if size <= INFINITE {
            memory::store_byte(at, 0, MINUS);
            at = at + 1;
        }
    }
    if size >= INFINITE {
        vessel mut word = INF;
        if size > INFINITE {
            word = NAN;
        }
        memory::store_four(at, 0, word);
        return at + 3 - place;
    }
    vessel mut exponent = size / FIRST;
    vessel mut mantissa = size - exponent * FIRST;
    if exponent != 0 {
        mantissa = mantissa + FIRST;
    } else if mantissa == 0 {
        memory::store_byte(at, 0, DIGIT);
        return at + 1 - place;
    } else {
        exponent = 1;
    }
    exponent = exponent - BIAS;
    if exponent <= 0 && exponent > -MANTISSA_BITS {
        vessel unit = two_to(-exponent);
        vessel whole = mantissa / unit;
        if whole * unit == mantissa {
            return write_digits(at, whole, count_digits(whole), 0) - place;
        }
    }
    // The least floats have no first bit.
    while mantissa < FIRST {
        mantissa = mantissa * 2;
        exponent = exponent - 1;
    }
    vessel end = write_with_powers(at, mantissa, exponent);
    if end != 0 {
        return end - place;
    }
    // Halve while nothing is left over, which makes the limbs of short fractions few.
    while exponent <= -8 && mantissa % 256 == 0 {
        mantissa = mantissa / 256;
        exponent = exponent + 8;
    }
    while exponent < 0 && mantissa % 2 == 0 {
        mantissa = mantissa / 2;
        exponent = exponent + 1;
    }
    return write_exactly(at, mantissa, exponent) - place;
}

extern "C" rite necrosis_rt_print_float(bits: int) {
    vessel text = work() + TEXT;
    vessel length = write_float(bits, text);
    memory::store_byte(text, length, NEWLINE);
    output::put(text, length + 1);
}

extern "C" rite necrosis_rt_display_float(bits: int) -> int {
    vessel written = work() + TEXT;
    vessel length = write_float(bits, written);
    vessel text = objects::necrosis_rt_new_text(length);
    memory::memcpy(text + BYTES, written, length);
    return text;
}

/* --------------------------------------------------------------- remainder */

// The exponent of a float without its sign, as a whole mantissa has it.
rite exponent_of(size: int) -> int {
    if size < FIRST {
        return 1;
    }
    return size / FIRST;
}

rite mantissa_of(size: int) -> int {
    if size < FIRST {
        return size;
    }
    return size % FIRST + FIRST;
}

/// What is left of a float after as many whole times another as fit, with its sign. This is
/// exact, as C's `fmod`.
extern "C" rite necrosis_rt_float_rem(left: int, right: int) -> int {
    vessel mut sign = 0;
    if left < 0 {
        sign = SIGN;
    }
    vessel size = left - sign;
    vessel mut unit = right;
    if right < 0 {
        unit = right - SIGN;
    }
    if size >= INFINITE || unit > INFINITE || unit == 0 {
        return SOME_NAN;
    }
    if size < unit {
        return left;
    }
    vessel mut divisor = mantissa_of(unit);
    vessel mut exponent = exponent_of(unit);
    vessel mut more = exponent_of(size) - exponent;
    vessel mut twos = 1;
    if more > 10 {
        // Twos that both numbers have change nothing but the size of the rest. Without them, the
        // divisor has fewer bits, and a step can be longer.
        while more >= 16 && divisor % 65536 == 0 {
            divisor = divisor / 65536;
            twos = twos * 65536;
            more = more - 16;
        }
        if more >= 8 && divisor % 256 == 0 {
            divisor = divisor / 256;
            twos = twos * 256;
            more = more - 8;
        }
        if more >= 4 && divisor % 16 == 0 {
            divisor = divisor / 16;
            twos = twos * 16;
            more = more - 4;
        }
        if more >= 2 && divisor % 4 == 0 {
            divisor = divisor / 4;
            twos = twos * 4;
            more = more - 2;
        }
        if more >= 1 && divisor % 2 == 0 {
            divisor = divisor / 2;
            twos = twos * 2;
            more = more - 1;
        }
    }
    // A rest and a mantissa have at most 53 bits, so at least ten more fit in a number.
    vessel mut rest = mantissa_of(size);
    if more > 10 {
        rest = rest % divisor;
        if rest == 0 {
            return sign;
        }
        vessel most = LARGEST / divisor;
        vessel mut count = 10;
        vessel mut factor = 1024;
        while factor <= most / 256 {
            factor = factor * 256;
            count = count + 8;
        }
        while factor <= most / 2 {
            factor = factor * 2;
            count = count + 1;
        }
        // Times a number that is known here takes less time.
        while count == 10 && more > 10 {
            rest = rest * 1024 % divisor;
            more = more - 10;
        }
        while more > count {
            rest = rest * factor % divisor;
            more = more - count;
        }
    }
    rest = rest * two_to(more) % divisor;
    if rest == 0 {
        return sign;
    }
    rest = rest * twos;
    while rest < FIRST / 256 && exponent > 8 {
        rest = rest * 256;
        exponent = exponent - 8;
    }
    while rest < FIRST && exponent > 1 {
        rest = rest * 2;
        exponent = exponent - 1;
    }
    // The first bit of a mantissa adds one to the exponent.
    return sign + (exponent - 1) * FIRST + rest;
}

/* ------------------------------------------------------------------ assert */

rite is_equal(left: int, right: int) -> bool {
    if left == right {
        // A NaN is not equal to itself.
        return left <= INFINITE && (left >= 0 || left <= SIGN + INFINITE);
    }
    // Both zeros are equal.
    return (left == 0 || left == SIGN) && (right == 0 || right == SIGN);
}

extern "C" rite necrosis_rt_assert_eq_float(actual: int, expected: int) {
    if is_equal(actual, expected) {
        return;
    }
    // "assert_eq failed (got ", ", expected " and ")" around both texts, each word with its
    // first letter in the lowest byte. If no float was written before, this takes the block to
    // work in. Without memory for it, the lesion is that of the allocation.
    vessel message = work() + TEXT;
    vessel start = message + BYTES;
    memory::store(start, 0, 7304685155295392609);
    memory::store(start, 8, 7234307576302018673);
    memory::store(start, 16, 35684457326624);
    vessel mut at = start + 22;
    at = at + write_float(actual, at);
    memory::store(at, 0, 8386658464824631340);
    memory::store(at, 8, 2122853);
    at = at + 11;
    at = at + write_float(expected, at);
    memory::store_byte(at, 0, CLOSE);
    memory::store(message, 0, at + 1 - start);
    lesions::necrosis_rt_panic(message);
}
