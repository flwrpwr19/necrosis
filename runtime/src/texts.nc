// The operations on texts.
//
// A text is the address of its length, and its bytes come after that. The sum of the
// lengths of texts in memory always fits in a number, so that nothing checks it.

graft counts;
graft memory;
graft objects;
graft scalars;
graft unicode;
graft values;
graft vectors;

fossil BYTES: int = 8;
fossil MINUS: int = 45;
fossil PLUS: int = 43;
fossil DIGIT: int = 48;
// The least number without its last digit.
fossil TENTH: int = -922337203685477580;
fossil MOST_BYTE: int = 255;

// Parts of messages, which are numbers for the reason that `files` gives. Some share bytes with
// the one before.
fossil BYTE: int = 139141085538; // "byte "
fossil BYTE_SIZE: int = 5;
fossil IS_NOT: int = 2338616625293650208; // " is not "
fossil NOT_UTF8: int = 4047968968095331439; // "ot UTF-8"
fossil NOT_UTF8_SIZE: int = 13;
fossil BETWEEN: int = 2336916743122085218; // "between "
fossil ZERO: int = 3833161848566390832; // "0 and 25"
fossil AND_LAST: int = 3834025772481143072; // " and 255"
fossil NOT_BETWEEN_SIZE: int = 25;

/* --------------------------------------------------------------- comparison */

expose extern "C" rite necrosis_rt_str_equal(left: int, right: int) -> int {
    vessel length = memory::load(left, 0);
    if length != memory::load(right, 0) {
        return 0;
    }
    // The last eight bytes overlap those before them, or the length, which is the same.
    vessel last = left + length;
    vessel other = right - left;
    vessel mut at = left + BYTES;
    while at < last {
        if memory::load(at, 0) != memory::load(at, other) {
            return 0;
        }
        at = at + 8;
    }
    if memory::load(last, 0) == memory::load(last, other) {
        return 1;
    }
    return 0;
}

// The bytes of UTF-8 are in the same order as the characters.
extern "C" rite necrosis_rt_str_compare(left: int, right: int) -> int {
    vessel length = memory::load(left, 0);
    vessel other_length = memory::load(right, 0);
    vessel mut stop = left + BYTES + length;
    if other_length < length {
        stop = left + BYTES + other_length;
    }
    vessel other = right - left;
    vessel mut at = left + BYTES;
    vessel last = stop - 8;
    while at <= last {
        if memory::load(at, 0) != memory::load(at, other) {
            break;
        }
        at = at + 8;
    }
    // The last eight bytes overlap those before them, or the lengths.
    if at > last && memory::load(last, 0) == memory::load(last, other) {
        at = stop;
    }
    while at < stop {
        vessel order = memory::load_byte(at, 0) - memory::load_byte(at, other);
        if order < 0 {
            return -1;
        } else if order > 0 {
            return 1;
        }
        at = at + 1;
    }
    if length < other_length {
        return -1;
    } else if length > other_length {
        return 1;
    }
    return 0;
}

/* -------------------------------------------------------------------- parts */

extern "C" rite necrosis_rt_str_len(text: int) -> int {
    return memory::load(text, 0);
}

extern "C" rite necrosis_rt_str_concat(left: int, right: int) -> int {
    vessel first = memory::load(left, 0);
    vessel second = memory::load(right, 0);
    vessel joined = objects::necrosis_rt_new_text(first + second);
    memory::memcpy(joined + BYTES, left + BYTES, first);
    memory::memcpy(joined + BYTES + first, right + BYTES, second);
    return joined;
}

// The bytes from one place to another as a text, which is the same one for all of them.
rite copy(text: int, start: int, end: int) -> int {
    if start == 0 && end == memory::load(text, 0) {
        counts::necrosis_rt_retain(text);
        return text;
    }
    vessel length = end - start;
    vessel part = objects::necrosis_rt_new_text(length);
    if length <= 32 {
        // Eight bytes at a time, counted from the object. The last eight can overlap the
        // length, which is stored again.
        vessel from = text + start;
        vessel mut at = BYTES;
        while at < length {
            memory::store(part, at, memory::load(from, at));
            at = at + 8;
        }
        memory::store(part, length, memory::load(from, length));
        memory::store(part, 0, length);
    } else {
        memory::memcpy(part + BYTES, text + BYTES + start, length);
    }
    return part;
}

extern "C" rite necrosis_rt_str_trim(text: int) -> int {
    vessel bytes = text + BYTES;
    vessel length = memory::load(text, 0);
    vessel mut start = 0;
    while start < length {
        vessel scalar = scalars::read(bytes + start);
        if !unicode::is_space(scalar) {
            break;
        }
        start = start + scalars::size(scalar);
    }
    vessel mut end = length;
    while end > start {
        vessel mut last = end - 1;
        while !is_first(memory::load_byte(bytes, last)) {
            last = last - 1;
        }
        if !unicode::is_space(scalars::read(bytes + last)) {
            break;
        }
        end = last;
    }
    return copy(text, start, end);
}

// Whether a character starts with this byte.
rite is_first(byte: int) -> bool {
    return byte < 128 || byte >= 192;
}

// Whether a character starts or the text ends here.
rite is_boundary(text: int, at: int) -> bool {
    if at == memory::load(text, 0) {
        return true;
    }
    return is_first(memory::load_byte(text + BYTES, at));
}

extern "C" rite necrosis_rt_str_slice(text: int, start: int, end: int) -> int {
    if start < 0 || end < start || end > memory::load(text, 0) || !is_boundary(text, start) || !is_boundary(text, end) {
        return values::necrosis_rt_option_none();
    }
    return values::necrosis_rt_option_wrap(values::TEXT, copy(text, start, end));
}

extern "C" rite necrosis_rt_str_byte_at(text: int, index: int) -> int {
    if index < 0 || index >= memory::load(text, 0) {
        return values::necrosis_rt_option_none();
    }
    return values::necrosis_rt_option_wrap(values::INT, memory::load_byte(text + BYTES, index));
}

// Split between all characters, with an empty text at both ends.
rite split_all(text: int, parts: int) {
    vessel length = memory::load(text, 0);
    vectors::necrosis_rt_str_vec_push(parts, copy(text, 0, 0));
    vessel mut at = 0;
    while at < length {
        vessel next = at + scalars::width(memory::load_byte(text + BYTES, at));
        vectors::necrosis_rt_str_vec_push(parts, copy(text, at, next));
        at = next;
    }
    vectors::necrosis_rt_str_vec_push(parts, copy(text, length, length));
}

rite is_same(left: int, right: int, count: int) -> bool {
    for i in 0..count {
        if memory::load_byte(left, i) != memory::load_byte(right, i) {
            return false;
        }
    }
    return true;
}

extern "C" rite necrosis_rt_str_split(text: int, separator: int) -> int {
    vessel parts = vectors::necrosis_rt_vec_new(values::TEXT);
    vessel size = memory::load(separator, 0);
    if size == 0 {
        split_all(text, parts);
        return parts;
    }
    vessel bytes = text + BYTES;
    vessel length = memory::load(text, 0);
    vessel first = memory::load_byte(separator + BYTES, 0);
    vessel mut start = 0;
    vessel mut at = 0;
    while at + size <= length {
        vessel found = memory::memchr(bytes + at, first, length - at - size + 1);
        if found == 0 {
            break;
        }
        at = found - bytes;
        if size == 1 || is_same(found, separator + BYTES, size) {
            vectors::necrosis_rt_str_vec_push(parts, copy(text, start, at));
            at = at + size;
            start = at;
        } else {
            at = at + 1;
        }
    }
    vectors::necrosis_rt_str_vec_push(parts, copy(text, start, length));
    return parts;
}

/* ------------------------------------------------------------------ numbers */

// The number that a text stands for. It is below zero until the end, as the least number
// has no counterpart above.
extern "C" rite necrosis_rt_str_parse(text: int) -> int {
    vessel length = memory::load(text, 0);
    if length == 0 {
        return values::necrosis_rt_option_none();
    }
    vessel first = memory::load_byte(text, BYTES);
    vessel is_negative = first == MINUS;
    vessel mut at = 0;
    if is_negative || first == PLUS {
        at = 1;
    }
    if at == length {
        return values::necrosis_rt_option_none();
    }
    // The last digit that fits after the tenth part of the least number.
    vessel mut last = 7;
    if is_negative {
        last = 8;
    }
    vessel mut value = 0;
    while at < length {
        vessel digit = memory::load_byte(text + BYTES, at) - DIGIT;
        if digit < 0 || digit > 9 || value <= TENTH && (value < TENTH || digit > last) {
            return values::necrosis_rt_option_none();
        }
        value = value * 10 - digit;
        at = at + 1;
    }
    if !is_negative {
        value = -value;
    }
    return values::necrosis_rt_option_wrap(values::INT, value);
}

expose extern "C" rite necrosis_rt_display_int(value: int) -> int {
    vessel mut rest = value;
    vessel mut length = 2;
    if value > 0 {
        rest = -value;
    }
    if value >= 0 {
        length = 1;
    }
    // A number has nineteen digits at most.
    vessel mut limit = -10;
    vessel mut digits = 1;
    while digits < 19 && rest <= limit {
        limit = limit * 10;
        digits = digits + 1;
        length = length + 1;
    }
    vessel text = objects::necrosis_rt_new_text(length);
    if value < 0 {
        memory::store_byte(text, BYTES, MINUS);
    }
    vessel mut at = text + BYTES + length;
    for _ in 0..digits {
        vessel next = rest / 10;
        at = at - 1;
        memory::store_byte(at, 0, DIGIT + next * 10 - rest);
        rest = next;
    }
    return text;
}

/* --------------------------------------------------------------- from bytes */

/// A text that starts with "byte " and a number, and has room for `more` bytes after them.
expose rite about_byte(number: int, more: int) -> int {
    vessel digits = necrosis_rt_display_int(number);
    vessel count = memory::load(digits, 0);
    vessel text = objects::necrosis_rt_new_text(BYTE_SIZE + count + more);
    memory::store(text, BYTES, BYTE);
    memory::memcpy(text + BYTES + BYTE_SIZE, digits + BYTES, count);
    counts::necrosis_rt_release(digits);
    return text;
}

rite not_utf8(place: int) -> int {
    vessel text = about_byte(place, NOT_UTF8_SIZE);
    vessel end = text + BYTES + memory::load(text, 0);
    memory::store(end, -NOT_UTF8_SIZE, IS_NOT);
    memory::store(end, -8, NOT_UTF8);
    return values::necrosis_rt_result_err(text);
}

rite not_between(place: int) -> int {
    vessel text = about_byte(place, NOT_BETWEEN_SIZE);
    vessel at = text + BYTES + memory::load(text, 0) - NOT_BETWEEN_SIZE;
    memory::store(at, 0, IS_NOT);
    memory::store(at, 8, BETWEEN);
    memory::store(at, 16, ZERO);
    memory::store(at, 17, AND_LAST);
    return values::necrosis_rt_result_err(text);
}

/// The text with a byte for each number. All numbers are checked before the characters.
extern "C" rite necrosis_rt_str_from_bytes(vector: int) -> int {
    vessel count = memory::load(vector, vectors::LENGTH);
    vessel numbers = memory::load(vector, vectors::VALUES);
    vessel text = objects::necrosis_rt_new_text(count);
    for i in 0..count {
        vessel value = memory::load(numbers, i * 8);
        if value < 0 || value > MOST_BYTE {
            counts::necrosis_rt_release(text);
            return not_between(i);
        }
        memory::store_byte(text + BYTES, i, value);
    }
    vessel broken = scalars::first_broken(text + BYTES, count);
    if broken >= 0 {
        counts::necrosis_rt_release(text);
        return not_utf8(broken);
    }
    return values::necrosis_rt_result_ok_str(text);
}

/* -------------------------------------------------------------- other texts */

extern "C" rite necrosis_rt_display_char(value: int) -> int {
    vessel text = objects::necrosis_rt_new_text(scalars::size(value));
    scalars::write(text + BYTES, value);
    return text;
}

extern "C" rite necrosis_rt_display_bool(value: int) -> int {
    vessel mut length = 5;
    vessel mut letters = 435728179558; // "false", the first letter in the lowest byte
    if value != 0 {
        length = 4;
        letters = 1702195828; // "true"
    }
    vessel text = objects::necrosis_rt_new_text(length);
    for i in 0..length {
        memory::store_byte(text + BYTES, i, letters);
        letters = letters / 256;
    }
    return text;
}

extern "C" rite necrosis_rt_display_str(text: int) -> int {
    counts::necrosis_rt_retain(text);
    return text;
}

// All texts of a vector as one.
extern "C" rite necrosis_rt_format_join(parts: int) -> int {
    vessel count = memory::load(parts, vectors::LENGTH);
    vessel values = memory::load(parts, vectors::VALUES);
    vessel mut length = 0;
    for i in 0..count {
        length = length + memory::load(memory::load(values, i * 8), 0);
    }
    vessel text = objects::necrosis_rt_new_text(length);
    vessel mut at = text + BYTES;
    for i in 0..count {
        vessel part = memory::load(values, i * 8);
        vessel size = memory::load(part, 0);
        memory::memcpy(at, part + BYTES, size);
        at = at + size;
    }
    return text;
}

/* --------------------------------------------------------------- upper case */

// Write the upper case of a character, which has up to three others, or only find how
// many bytes it needs if there is no address. The result is the address after it.
rite raise(at: int, scalar: int, is_written: bool) -> int {
    vessel mut next = at;
    vessel mut rest = unicode::uppercase(scalar);
    while rest != 0 {
        vessel one = rest % unicode::PLACE;
        if is_written {
            next = scalars::write(next, one);
        } else {
            next = next + scalars::size(one);
        }
        rest = rest / unicode::PLACE;
    }
    return next;
}

// Write a text in upper case, or only find its length.
rite raise_all(text: int, to: int, is_written: bool) -> int {
    vessel stop = text + BYTES + memory::load(text, 0);
    vessel mut from = text + BYTES;
    vessel mut at = to;
    while from < stop {
        vessel mut scalar = memory::load_byte(from, 0);
        if scalar < 128 {
            if scalar >= 97 && scalar <= 122 {
                scalar = scalar - 32;
            }
            if is_written {
                memory::store_byte(at, 0, scalar);
            }
            at = at + 1;
            from = from + 1;
        } else {
            vessel size = scalars::width(scalar);
            // The zero has no others after it.
            at = raise(at, scalars::read(from), is_written);
            from = from + size;
        }
    }
    return at;
}

extern "C" rite necrosis_rt_str_uppercase(text: int) -> int {
    vessel raised = objects::necrosis_rt_new_text(raise_all(text, 0, false));
    raise_all(text, raised + BYTES, true);
    return raised;
}
