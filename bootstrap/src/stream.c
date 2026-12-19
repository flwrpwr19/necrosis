#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <inttypes.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/types.h>

/*
 * Bootstrap transport. One mutable line buffer and one array of field offsets
 * are reused until EOF. Necrosis owns the MIR grammar and retains no C pointers.
 */
static char *line;
static size_t line_capacity;
static size_t *fields;
static size_t field_capacity;
static size_t field_count;
static int64_t number;
static uint8_t *slots[2];
static size_t slot_capacity[2];
static size_t slot_count[2];

/* Seekable inputs are replayed in place. Pipes use an anonymous spool. */
static FILE *input;
static FILE *spool;
static off_t start;

int64_t bootstrap_prepare_input(void) {
    input = stdin;
    start = ftello(stdin);
    if (start >= 0) return 1;
    clearerr(stdin);
    spool = tmpfile();
    return spool != NULL;
}

int64_t bootstrap_replay_input(void) {
    if (spool) {
        if (fflush(spool) != 0) return 0;
        input = spool;
        start = 0;
    }
    return fseeko(input, start, SEEK_SET) == 0;
}

static bool utf8(const unsigned char *input, size_t length) {
    for (size_t i = 0; i < length;) {
        unsigned char lead = input[i++];
        if (lead < 0x80) {
            if (!lead) return false;
            continue;
        }
        if (lead < 0xc2 || lead > 0xf4) return false;
        size_t trailing = lead < 0xe0 ? 1 : lead < 0xf0 ? 2 : 3;
        if (length - i < trailing) return false;
        unsigned char first = input[i];
        if ((lead == 0xe0 && first < 0xa0) || (lead == 0xed && first >= 0xa0) ||
            (lead == 0xf0 && first < 0x90) || (lead == 0xf4 && first >= 0x90)) return false;
        while (trailing--) {
            if ((input[i++] & 0xc0) != 0x80) return false;
        }
    }
    return true;
}

static bool whitespace(char byte) {
    return byte == ' ' || byte == '\t' || byte == '\r' || byte == '\n' ||
           byte == '\v' || byte == '\f';
}

int64_t bootstrap_next_line(void) {
    field_count = 0;
    ssize_t length = getline(&line, &line_capacity, input);
    if (length < 0) return feof(input) && !ferror(input) ? 0 : -1;
    if (spool && input == stdin &&
        fwrite(line, 1, (size_t)length, spool) != (size_t)length) return -1;
    if (!utf8((const unsigned char *)line, (size_t)length)) return -2;
    for (size_t offset = 0; offset < (size_t)length;) {
        if (whitespace(line[offset])) {
            ++offset;
            continue;
        }
        if (field_count == field_capacity) {
            if (field_capacity > SIZE_MAX / sizeof(*fields) / 2) return -1;
            size_t capacity = field_capacity ? field_capacity * 2 : 16;
            size_t *expanded = realloc(fields, capacity * sizeof(*fields));
            if (!expanded) return -1;
            fields = expanded;
            field_capacity = capacity;
        }
        fields[field_count++] = offset;
        while (offset < (size_t)length && !whitespace(line[offset])) ++offset;
        line[offset++] = '\0';
    }
    return 1;
}

int64_t bootstrap_field_count(void) {
    return (int64_t)field_count;
}

static const char *field(int64_t index) {
    if (index < 0 || (uint64_t)index >= field_count) return "";
    return line + fields[index];
}

/* Keyword categories are shared with the Necrosis reader. */
enum keyword {
    MIR = 1, RITE, NAME, LOCALS, TEMPS, BLOCK, END, AT,
    EXTERN, PANIC, RETURN, JUMP, BRANCH, SWITCH,
    DROP_OWNED, UNARY_OR_SLOT, BINARY, OWNED_VEC, CALL, OWNED_COLLECTION, ONE, LOAD, STORE, STRING, NEG, NOT, RELATIONAL, EQUALITY,
    STORE_REF, UNDERSCORE
};

int64_t bootstrap_keyword(int64_t index) {
    static const struct { const char *word; enum keyword kind; } keywords[] = {
        {"at", AT}, {"return", RETURN}, {"load", LOAD}, {"store", STORE},
        {"call", CALL}, {"block", BLOCK}, {"end", END}, {"rite", RITE},
        {"name", NAME}, {"locals", LOCALS}, {"temps", TEMPS}, {"mir", MIR}, {"1", ONE},
        {"extern", EXTERN}, {"panic", PANIC}, {"jump", JUMP}, {"branch", BRANCH},
        {"switch", SWITCH}, {"drop_owned", DROP_OWNED}, {"string", STRING},
        {"borrow_local", UNARY_OR_SLOT}, {"load_ref", UNARY_OR_SLOT},
        {"store_ref", STORE_REF}, {"take_owned", UNARY_OR_SLOT},
        {"read_owned", UNARY_OR_SLOT}, {"neg", NEG}, {"not", NOT},
        {"add", BINARY}, {"sub", BINARY}, {"mul", BINARY}, {"div", BINARY},
        {"rem", BINARY}, {"eq", EQUALITY}, {"ne", EQUALITY}, {"lt", RELATIONAL},
        {"le", RELATIONAL}, {"gt", RELATIONAL}, {"ge", RELATIONAL},
        {"owned_vec", OWNED_VEC}, {"owned_collection", OWNED_COLLECTION}, {"_", UNDERSCORE}
    };
    const char *word = field(index);
    for (size_t i = 0; i < sizeof(keywords) / sizeof(*keywords); ++i) {
        if (strcmp(word, keywords[i].word) == 0) return keywords[i].kind;
    }
    return 0;
}

int64_t bootstrap_colons(int64_t index) {
    int64_t count = 0;
    for (const char *word = field(index); *word; ++word) {
        if (*word == ':') ++count;
    }
    return count;
}

int64_t bootstrap_parse_int(int64_t index, int64_t component) {
    const char *word = field(index);
    if (component < -1 || component > 2) return 0;
    for (int64_t i = 0; i < component; ++i) {
        word = strchr(word, ':');
        if (!word) return 0;
        ++word;
    }
    char *end;
    errno = 0;
    intmax_t parsed = strtoimax(word, &end, 10);
    if (errno == ERANGE || end == word || parsed < INT64_MIN || parsed > INT64_MAX) return 0;
    if (*end && (component < 0 || *end != ':')) return 0;
    number = (int64_t)parsed;
    return 1;
}

int64_t bootstrap_integer(void) {
    return number;
}

/* Compact storage for the current rite. The high bit is set by the verifier. */
int64_t bootstrap_slot_reset(int64_t table, int64_t count) {
    if (table < 0 || table > 1 || count < 0 || (uint64_t)count > SIZE_MAX) return 0;
    size_t capacity = slot_capacity[table];
    if (capacity < (size_t)count) {
        capacity = capacity ? capacity : 16;
        while (capacity < (size_t)count) {
            if (capacity > SIZE_MAX / 2) return 0;
            capacity *= 2;
        }
        uint8_t *expanded = realloc(slots[table], capacity);
        if (!expanded) return 0;
        slots[table] = expanded;
        slot_capacity[table] = capacity;
    }
    slot_count[table] = (size_t)count;
    return 1;
}

int64_t bootstrap_slot_get(int64_t table, int64_t index) {
    if (table < 0 || table > 1 || index < 0 || (uint64_t)index >= slot_count[table]) return -1;
    return slots[table][index];
}

int64_t bootstrap_slot_set(int64_t table, int64_t index, int64_t value) {
    if (table < 0 || table > 1 || index < 0 || (uint64_t)index >= slot_count[table] ||
        value < 0 || value > UINT8_MAX) return 0;
    slots[table][index] = (uint8_t)value;
    return 1;
}

enum tissue { VOID = 1, INT, BOOL, FLOAT, CHAR, STR, OPAQUE };

int64_t bootstrap_tissue(int64_t index) {
    const char *word = field(index);
    if (!*word) return 0;
    if (strcmp(word, "void") == 0) return VOID;
    if (strcmp(word, "int") == 0) return INT;
    if (strcmp(word, "bool") == 0) return BOOL;
    if (strcmp(word, "float") == 0) return FLOAT;
    if (strcmp(word, "char") == 0) return CHAR;
    if (strcmp(word, "str") == 0) return STR;
    return OPAQUE;
}

static bool hex_value(const char *word, size_t max_digits, uint32_t *scalar) {
    size_t digits = 0;
    uint32_t value = 0;
    while (*word) {
        char byte = *word++;
        unsigned digit;
        if (byte >= '0' && byte <= '9') digit = (unsigned)(byte - '0');
        else if (byte >= 'a' && byte <= 'f') digit = (unsigned)(byte - 'a') + 10;
        else if (byte >= 'A' && byte <= 'F') digit = (unsigned)(byte - 'A') + 10;
        else return false;
        if (++digits > max_digits) return false;
        if (scalar) value = value * 16 + digit;
    }
    if (scalar) *scalar = value;
    return digits != 0;
}

/* Negative tags distinguish temporary references from literal tissues. */
int64_t bootstrap_operand(int64_t index) {
    const char *word = field(index);
    if (*word == '%') {
        ++word;
        if (*word < '0' || *word > '9') return 0;
        errno = 0;
        char *end;
        intmax_t parsed = strtoimax(word, &end, 10);
        if (errno == ERANGE || *end || parsed >= INT64_MAX) return 0;
        number = (int64_t)parsed;
        return -1;
    }
    if (strcmp(word, "true") == 0 || strcmp(word, "false") == 0) return BOOL;
    if (strncmp(word, "f64:", 4) == 0) return hex_value(word + 4, 16, NULL) ? FLOAT : 0;
    if (strncmp(word, "char:", 5) == 0) {
        uint32_t scalar;
        if (!hex_value(word + 5, 8, &scalar) || scalar > 0x10ffff ||
            (scalar >= 0xd800 && scalar <= 0xdfff)) return 0;
        return CHAR;
    }
    return bootstrap_parse_int(index, -1) ? INT : 0;
}

/* Sorted descriptors plus a packed byte vector of return and parameter tags. */
struct signature {
    int64_t symbol;
    uint32_t offset;
    uint32_t parameters;
};

static struct signature *signatures;
static size_t signature_count;
static size_t signature_capacity;
static uint8_t *signature_tags;
static size_t tag_count;
static size_t tag_capacity;
static const struct signature *selected;

int64_t bootstrap_add_signature(int64_t symbol, int64_t parameters, int64_t result) {
    if (symbol < 0 || parameters < 0 || (uint64_t)parameters > slot_count[0] ||
        result < 1 || result > UINT8_MAX ||
        (uint64_t)parameters + 1 > UINT32_MAX - tag_count) return 0;
    if (signature_count == signature_capacity) {
        if (signature_capacity > SIZE_MAX / sizeof(*signatures) / 2) return 0;
        size_t capacity = signature_capacity ? signature_capacity * 2 : 64;
        struct signature *expanded = realloc(signatures, capacity * sizeof(*signatures));
        if (!expanded) return 0;
        signatures = expanded;
        signature_capacity = capacity;
    }
    size_t needed = tag_count + (size_t)parameters + 1;
    if (needed > tag_capacity) {
        size_t capacity = tag_capacity ? tag_capacity : 64;
        while (capacity < needed) {
            if (capacity > SIZE_MAX / 2) return 0;
            capacity *= 2;
        }
        uint8_t *expanded = realloc(signature_tags, capacity);
        if (!expanded) return 0;
        signature_tags = expanded;
        tag_capacity = capacity;
    }
    signatures[signature_count++] = (struct signature){symbol, (uint32_t)tag_count, (uint32_t)parameters};
    signature_tags[tag_count++] = (uint8_t)result;
    if (parameters) memcpy(signature_tags + tag_count, slots[0], (size_t)parameters);
    tag_count = needed;
    return 1;
}

static int compare_signatures(const void *left, const void *right) {
    int64_t a = ((const struct signature *)left)->symbol;
    int64_t b = ((const struct signature *)right)->symbol;
    return (a > b) - (a < b);
}

int64_t bootstrap_sort_signatures(void) {
    if (signature_count > 1) {
        qsort(signatures, signature_count, sizeof(*signatures), compare_signatures);
    }
    for (size_t i = 1; i < signature_count; ++i) {
        if (signatures[i - 1].symbol == signatures[i].symbol) return signatures[i].symbol;
    }
    return -1;
}

int64_t bootstrap_rite_callee(int64_t index) {
    const char *word = field(index);
    if (*word != '@') return -1; /* Intrinsic spelling. */
    ++word;
    if (*word < '0' || *word > '9') return -2;
    errno = 0;
    char *end;
    intmax_t parsed = strtoimax(word, &end, 10);
    if (errno == ERANGE || *end || parsed > INT64_MAX) return -2;
    return (int64_t)parsed;
}

int64_t bootstrap_select_signature(int64_t symbol) {
    struct signature key = {.symbol = symbol};
    selected = signature_count
        ? bsearch(&key, signatures, signature_count, sizeof(*signatures), compare_signatures)
        : NULL;
    return selected ? (int64_t)selected->parameters : -1;
}

int64_t bootstrap_signature_tag(int64_t index) {
    if (!selected || index < 0 || (uint64_t)index > selected->parameters) return 0;
    return signature_tags[(size_t)selected->offset + (size_t)index];
}

void bootstrap_close_input(void) {
    if (spool) fclose(spool);
    free(line);
    free(fields);
    for (size_t i = 0; i < 2; ++i) free(slots[i]);
    free(signatures);
    free(signature_tags);
}

/* Reusable integer storage. Graph and dominance rules live in flow.nc. */
enum { FLOW_BUFFERS = 6 };
static struct {
    int64_t *items;
    size_t count;
    size_t capacity;
} flow_buffers[FLOW_BUFFERS];

void bootstrap_flow_reset(void) {
    for (size_t i = 0; i < FLOW_BUFFERS; ++i) flow_buffers[i].count = 0;
}

int64_t bootstrap_flow_count(int64_t buffer) {
    if (buffer < 0 || buffer >= FLOW_BUFFERS) abort();
    return (int64_t)flow_buffers[buffer].count;
}

int64_t bootstrap_flow_get(int64_t buffer, int64_t index) {
    if (buffer < 0 || buffer >= FLOW_BUFFERS || index < 0 ||
        (uint64_t)index >= flow_buffers[buffer].count) abort();
    return flow_buffers[buffer].items[index];
}

int64_t bootstrap_flow_put(int64_t buffer, int64_t index, int64_t value) {
    if (buffer < 0 || buffer >= FLOW_BUFFERS || index < 0 ||
        (uint64_t)index > flow_buffers[buffer].count) abort();
    if ((uint64_t)index == flow_buffers[buffer].capacity) {
        size_t capacity = flow_buffers[buffer].capacity;
        if (capacity > SIZE_MAX / sizeof(int64_t) / 2) return 0;
        capacity = capacity ? capacity * 2 : 16;
        int64_t *items = realloc(flow_buffers[buffer].items, capacity * sizeof(*items));
        if (!items) return 0;
        flow_buffers[buffer].items = items;
        flow_buffers[buffer].capacity = capacity;
    }
    flow_buffers[buffer].items[index] = value;
    if ((uint64_t)index == flow_buffers[buffer].count) ++flow_buffers[buffer].count;
    return 1;
}

void bootstrap_flow_close(void) {
    for (size_t i = 0; i < FLOW_BUFFERS; ++i) free(flow_buffers[i].items);
}
