/* Included after the String and variant helpers and the Unicode tables. */

// Every native String already holds validated UTF-8.
static uint32_t next_scalar(const String *string, size_t *offset) {
    unsigned char lead = string->bytes[(*offset)++];
    if (lead < 0x80) {
        return lead;
    }
    unsigned remaining = lead < 0xe0 ? 1 : lead < 0xf0 ? 2 : 3;
    uint32_t scalar = lead & (0x7fU >> (remaining + 1));
    while (remaining--) {
        scalar = (scalar << 6) | (string->bytes[(*offset)++] & 0x3fU);
    }
    return scalar;
}

static const String *copy_range(const String *input, size_t start, size_t end) {
    if (start == 0 && end == input->length) {
        necrosis_rt_retain(input);
        return input;
    }
    size_t length = end - start;
    String *output = string_alloc(length);
    if (length <= 32) {
        /* Eight bytes at a time, counted from the object. The last eight can overlap
         * the length, which is stored again. */
        const unsigned char *from = (const unsigned char *)input + start;
        unsigned char *to = (unsigned char *)output;
        for (size_t at = sizeof(String); at < length; at += 8) {
            memcpy(to + at, from + at, 8);
        }
        memcpy(to + length, from + length, 8);
        output->length = length;
    } else {
        memcpy(output->bytes, input->bytes + start, length);
    }
    return output;
}

/* The first place of a byte, or null. A place in the first 16 bytes needs no call. */
static const unsigned char *find_byte(const unsigned char *bytes, unsigned char byte, size_t length) {
    const uint64_t ones = UINT64_C(0x0101010101010101);
    size_t at = 0;
    for (; at < 16 && length - at >= 8; at += 8) {
        uint64_t word;
        memcpy(&word, bytes + at, 8);
        word ^= byte * ones;
        /* The lowest bit set is in the first byte that is now zero. */
        uint64_t found = (word - ones) & ~word & (ones << 7);
        if (found) {
            return bytes + at + __builtin_ctzll(found) / 8;
        }
    }
    return memchr(bytes + at, byte, length - at);
}

static int is_space(uint32_t code) {
    for (size_t index = 0; index < sizeof(whitespace_table) / sizeof(*whitespace_table); ++index) {
        if (whitespace_table[index] >= code) {
            return whitespace_table[index] == code;
        }
    }
    return 0;
}

const void *necrosis_rt_str_trim(const void *handle) {
    const String *input = handle;
    size_t start = input->length;
    size_t end = start;
    for (size_t offset = 0; offset < input->length;) {
        size_t previous = offset;
        if (!is_space(next_scalar(input, &offset))) {
            if (start == input->length) {
                start = previous;
            }
            end = offset;
        }
    }
    return copy_range(input, start, end);
}

static int is_boundary(const String *input, size_t offset) {
    return offset == input->length || (input->bytes[offset] & 0xc0U) != 0x80;
}

const void *necrosis_rt_str_slice(const void *handle, int64_t start, int64_t end) {
    const String *input = handle;
    if (start < 0 || end < start || (uint64_t)end > input->length
            || !is_boundary(input, (size_t)start) || !is_boundary(input, (size_t)end)) {
        return necrosis_rt_option_none();
    }
    const String *slice = copy_range(input, (size_t)start, (size_t)end);
    return necrosis_rt_option_wrap(PAYLOAD_STR, (uintptr_t)slice);
}

const void *necrosis_rt_str_byte_at(const void *handle, int64_t index) {
    const String *input = handle;
    if (index < 0 || (uint64_t)index >= input->length) {
        return necrosis_rt_option_none();
    }
    return some_int(input->bytes[index]);
}

void *necrosis_rt_str_split(const void *handle, const void *separator) {
    const String *input = handle;
    const String *delimiter = separator;
    Vector *parts = necrosis_rt_vec_new(PAYLOAD_STR);
    if (!delimiter->length) {
        necrosis_rt_str_vec_push(parts, copy_range(input, 0, 0));
        for (size_t offset = 0; offset < input->length;) {
            size_t start = offset;
            next_scalar(input, &offset);
            necrosis_rt_str_vec_push(parts, copy_range(input, start, offset));
        }
        necrosis_rt_str_vec_push(parts, copy_range(input, input->length, input->length));
        return parts;
    }

    size_t start = 0;
    for (size_t offset = 0; delimiter->length <= input->length - offset;) {
        size_t candidates = input->length - offset - delimiter->length + 1;
        const unsigned char *next = find_byte(input->bytes + offset, delimiter->bytes[0], candidates);
        if (!next) {
            break;
        }
        offset = (size_t)(next - input->bytes);
        if (delimiter->length == 1
                || memcmp(next, delimiter->bytes, delimiter->length) == 0) {
            necrosis_rt_str_vec_push(parts, copy_range(input, start, offset));
            offset += delimiter->length;
            start = offset;
        } else {
            ++offset;
        }
    }
    necrosis_rt_str_vec_push(parts, copy_range(input, start, input->length));
    return parts;
}

const void *necrosis_rt_str_parse(const void *handle) {
    const String *input = handle;
    if (!input->length) {
        return necrosis_rt_option_none();
    }
    unsigned char first = input->bytes[0];
    int negative = first == '-';
    size_t offset = negative || first == '+';
    if (offset == input->length) {
        return necrosis_rt_option_none();
    }
    uint64_t limit = (uint64_t)INT64_MAX + (unsigned)negative;
    uint64_t magnitude = 0;
    for (; offset < input->length; ++offset) {
        unsigned char byte = input->bytes[offset];
        if (byte < '0' || byte > '9') {
            return necrosis_rt_option_none();
        }
        unsigned digit = byte - '0';
        if (magnitude > (limit - digit) / 10) {
            return necrosis_rt_option_none();
        }
        magnitude = magnitude * 10 + digit;
    }
    int64_t value = !negative ? (int64_t)magnitude
        : magnitude == limit ? INT64_MIN : -(int64_t)magnitude;
    return some_int(value);
}

static const struct UppercaseMapping *find_uppercase(uint32_t code) {
    size_t low = 0;
    size_t high = sizeof(uppercase_table) / sizeof(*uppercase_table);
    while (low < high) {
        size_t middle = low + (high - low) / 2;
        const struct UppercaseMapping *candidate = &uppercase_table[middle];
        if (candidate->code == code) {
            return candidate;
        }
        if (candidate->code < code) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    return NULL;
}

static size_t uppercase_bytes(const String *input, unsigned char *output) {
    size_t length = 0;
    for (size_t offset = 0; offset < input->length;) {
        size_t start = offset;
        uint32_t code = next_scalar(input, &offset);
        const struct UppercaseMapping *mapping = find_uppercase(code);
        const unsigned char *bytes = mapping ? mapping->bytes : input->bytes + start;
        size_t count = mapping ? mapping->length : offset - start;
        if (count > SIZE_MAX - length) {
            necrosis_rt_lesion_exit("lesion: uppercase string exceeds native size");
        }
        if (output) {
            memcpy(output + length, bytes, count);
        }
        length += count;
    }
    return length;
}

const void *necrosis_rt_str_uppercase(const void *handle) {
    const String *input = handle;
    String *output = string_alloc(uppercase_bytes(input, NULL));
    uppercase_bytes(input, output->bytes);
    return output;
}

void *necrosis_rt_read_line(void) {
    unsigned char *buffer = NULL;
    size_t length = 0;
    size_t capacity = 0;
    int error = 0;
    for (;;) {
        int byte = fgetc(stdin);
        if (byte == EOF) {
            if (ferror(stdin)) {
                error = errno ? errno : EIO;
            }
            break;
        }
        if (length == capacity) {
            if (capacity > SIZE_MAX / 2) {
                error = EOVERFLOW;
                break;
            }
            capacity = capacity ? capacity * 2 : 128;
            unsigned char *expanded = realloc(buffer, capacity);
            if (!expanded) {
                error = ENOMEM;
                break;
            }
            buffer = expanded;
        }
        buffer[length++] = (unsigned char)byte;
        if (byte == '\n') {
            break;
        }
    }
    if (!error && !valid_utf8(buffer, length)) {
        error = EILSEQ;
    }
    if (error) {
        free(buffer);
        return file_error(error);
    }
    String *line = string_alloc(length);
    if (length) {
        memcpy(line->bytes, buffer, length);
    }
    free(buffer);
    return necrosis_rt_result_ok_str(line);
}

static int argument_count;
static char **argument_values;

void necrosis_rt_set_args(int count, char **values) {
    argument_count = count;
    argument_values = values;
}

/* The arguments after the program's own name. */
void *necrosis_rt_args(void) {
    Vector *arguments = necrosis_rt_vec_new(PAYLOAD_STR);
    for (int index = 1; index < argument_count; ++index) {
        const char *argument = argument_values[index];
        if (!valid_utf8((const unsigned char *)argument, strlen(argument))) {
            necrosis_rt_lesion_exit("lesion: command-line argument is not valid UTF-8");
        }
        necrosis_rt_str_vec_push(arguments, string_copy(argument));
    }
    return arguments;
}

int64_t necrosis_rt_str_len(const void *handle) {
    const String *string = handle;
    if (string->length > INT64_MAX) {
        necrosis_rt_lesion_exit("lesion: string length exceeds int range");
    }
    return (int64_t)string->length;
}

/* Writes a number so that it stops before `end`, and gives its number of bytes. */
static size_t write_int(char *end, int64_t value) {
    uint64_t rest = value < 0 ? -(uint64_t)value : (uint64_t)value;
    char *at = end;
    do {
        *--at = (char)('0' + rest % 10);
        rest /= 10;
    } while (rest);
    if (value < 0) {
        *--at = '-';
    }
    return (size_t)(end - at);
}

const void *necrosis_rt_display_int(int64_t value) {
    char bytes[20];
    char *end = bytes + sizeof(bytes);
    size_t length = write_int(end, value);
    String *text = string_alloc(length);
    memcpy(text->bytes, end - length, length);
    return text;
}

const void *necrosis_rt_display_float(uint64_t bits) {
    char bytes[32];
    snprintf(bytes, sizeof(bytes), "%.17g", float_from_bits(bits));
    return string_copy(bytes);
}

const void *necrosis_rt_display_char(uint64_t value) {
    unsigned char bytes[4];
    size_t length = encode_char(value, bytes);
    String *text = string_alloc(length);
    memcpy(text->bytes, bytes, length);
    return text;
}

const void *necrosis_rt_display_bool(int64_t value) {
    return string_copy(value ? "true" : "false");
}

const void *necrosis_rt_display_str(const void *handle) {
    necrosis_rt_retain(handle);
    return handle;
}

const void *necrosis_rt_format_join(const void *handle) {
    const Vector *pieces = handle;
    size_t length = 0;
    for (size_t i = 0; i < pieces->length; ++i) {
        const String *piece = (const String *)(uintptr_t)pieces->values[i];
        if (piece->length > SIZE_MAX - length) {
            necrosis_rt_lesion_exit("lesion: formatted string exceeds native size");
        }
        length += piece->length;
    }
    String *text = string_alloc(length);
    size_t offset = 0;
    for (size_t i = 0; i < pieces->length; ++i) {
        const String *piece = (const String *)(uintptr_t)pieces->values[i];
        memcpy(text->bytes + offset, piece->bytes, piece->length);
        offset += piece->length;
    }
    return text;
}
