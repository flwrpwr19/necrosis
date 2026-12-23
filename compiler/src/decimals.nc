// The binary value of a decimal, as the bits of the nearest binary64.
//
// A decimal is one large integer over a power of ten. Both are vectors of parts below
// one billion, with the smallest part first.

graft std::collections::Vec;
graft lexer;

fossil PART: int = 1000000000;
fossil PART_DIGITS: int = 9;

/// The bits of infinity.
fossil INFINITE: int = 9218868437227405312;
fossil BIAS: int = 1023;
fossil LEAST_EXPONENT: int = -1022;
fossil MANTISSA_BITS: int = 52;

/// The first bit of a mantissa, which the bits of a number leave out.
fossil LEADING: int = 4503599627370496;

rite double(number: &mut Vec[int]) {
    vessel mut carry = 0;
    for i in 0..number.len() {
        vessel value = number[i] * 2 + carry;
        number[i] = value % PART;
        carry = value / PART;
    }
    if carry != 0 {
        number.push(carry);
    }
}

// The part of a number at this place, which is zero past its end.
rite part(number: &Vec[int], at: int) -> int {
    if at < number.len() {
        return number[at];
    }
    return 0;
}

// Below zero, zero or above zero, as the left number is to the right one.
rite compare(left: &Vec[int], right: &Vec[int]) -> int {
    vessel mut at = left.len();
    if right.len() > at {
        at = right.len();
    }
    while at > 0 {
        at = at - 1;
        vessel difference = part(left, at) - part(right, at);
        if difference != 0 {
            return difference;
        }
    }
    return 0;
}

// The left number is not below the right one.
rite subtract(left: &mut Vec[int], right: &Vec[int]) {
    vessel mut borrowed = 0;
    for i in 0..left.len() {
        vessel mut value = left[i] - part(right, i) - borrowed;
        borrowed = 0;
        if value < 0 {
            value = value + PART;
            borrowed = 1;
        }
        left[i] = value;
    }
}

// The digits of a decimal as one integer. The result is how many follow the point.
rite read(text: &str, start: int, end: int, number: &mut Vec[int]) -> int {
    vessel mut at = end;
    vessel mut value = 0;
    vessel mut scale = 1;
    vessel mut count = 0;
    vessel mut fraction = 0;
    while at > start {
        at = at - 1;
        vessel b = lexer::byte(text, at);
        if b == 46 {
            fraction = count;
        } else if lexer::is_digit(b) {
            value = value + (b - 48) * scale;
            scale = scale * 10;
            count = count + 1;
            if count % PART_DIGITS == 0 {
                number.push(value);
                value = 0;
                scale = 1;
            }
        }
    }
    number.push(value);
    return fraction;
}

rite power_of_ten(count: int) -> Vec[int] {
    vessel mut number = Vec::new();
    for _ in 0..count / PART_DIGITS {
        number.push(0);
    }
    vessel mut last = 1;
    for _ in 0..count % PART_DIGITS {
        last = last * 10;
    }
    number.push(last);
    return number;
}

/// The bits of a decimal without a sign. A tie goes to the even number.
expose rite bits(text: &str, start: int, end: int) -> int {
    vessel mut above = Vec::new();
    vessel fraction = read(text, start, end, &mut above);
    vessel mut below = power_of_ten(fraction);
    vessel zero = Vec::new();
    if compare(&above, &zero) == 0 {
        return 0;
    }
    // Bring the quotient to at least one and below two.
    vessel mut exponent = 0;
    while compare(&above, &below) < 0 {
        double(&mut above);
        exponent = exponent - 1;
        if exponent < LEAST_EXPONENT - MANTISSA_BITS - 1 {
            return 0;
        }
    }
    double(&mut below);
    while compare(&above, &below) >= 0 {
        double(&mut below);
        exponent = exponent + 1;
        if exponent > BIAS {
            return INFINITE;
        }
    }
    // The divisor stays doubled, so the dividend is doubled before each bit.
    vessel mut count = MANTISSA_BITS + 1;
    if exponent < LEAST_EXPONENT {
        count = count - (LEAST_EXPONENT - exponent);
    }
    vessel mut mantissa = 0;
    for _ in 0..count {
        double(&mut above);
        mantissa = mantissa * 2;
        if compare(&above, &below) >= 0 {
            subtract(&mut above, &below);
            mantissa = mantissa + 1;
        }
    }
    double(&mut above);
    vessel rest = compare(&above, &below);
    if rest > 0 || rest == 0 && mantissa % 2 == 1 {
        mantissa = mantissa + 1;
    }
    if exponent < LEAST_EXPONENT {
        return mantissa;
    }
    return (exponent + BIAS) * LEADING + mantissa - LEADING;
}
