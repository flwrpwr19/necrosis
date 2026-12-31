#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <inttypes.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/types.h>

#include "runtime.h"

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
static uint16_t *slots[2];
static size_t slot_capacity[2];
static size_t slot_count[2];

/* Seekable inputs are replayed in place. Pipes use an anonymous spool. */
static FILE *input;
static FILE *spool;
static off_t start;
static int64_t line_offset, next_offset;

static bool enabled(const char *name) {
    const char *value = getenv(name);
    return value && strcmp(value, "1") == 0;
}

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
    next_offset = start;
    return fseeko(input, start, SEEK_SET) == 0;
}

static bool copy_to_stdout(FILE *source) {
    char buffer[8192];
    size_t count;
    while ((count = fread(buffer, 1, sizeof(buffer), source)) != 0) {
        if (fwrite(buffer, 1, count, stdout) != count) return false;
    }
    return !ferror(source) && fflush(stdout) == 0;
}

static bool utf8(const unsigned char *input, size_t length, bool allow_nul) {
    for (size_t i = 0; i < length;) {
        unsigned char lead = input[i++];
        if (lead < 0x80) {
            if (!lead && !allow_nul) return false;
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
    if (length > INT64_MAX - next_offset) return -1;
    line_offset = next_offset;
    next_offset += length;
    if (spool && input == stdin &&
        fwrite(line, 1, (size_t)length, spool) != (size_t)length) return -1;
    if (!utf8((const unsigned char *)line, (size_t)length, false)) return -2;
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
    DROP_OWNED, BORROW_LOCAL, BINARY, OWNED_VEC, CALL, OWNED_COLLECTION, ONE, LOAD, STORE, STRING, NEG, NOT, RELATIONAL, EQUALITY,
    STORE_REF, UNDERSCORE, LOAD_REF, TAKE_OWNED, READ_OWNED, C_EXPORT, RELEASE, BITWISE, CONVERT,
    FROM_BYTES, HOLDS
};

int64_t bootstrap_keyword(int64_t index) {
    static const struct { const char *word; enum keyword kind; } keywords[] = {
        {"c_export", C_EXPORT}, {"at", AT}, {"return", RETURN}, {"load", LOAD}, {"store", STORE},
        {"call", CALL}, {"block", BLOCK}, {"end", END}, {"rite", RITE},
        {"name", NAME}, {"locals", LOCALS}, {"temps", TEMPS}, {"mir", MIR}, {"1", ONE},
        {"extern", EXTERN}, {"panic", PANIC}, {"jump", JUMP}, {"branch", BRANCH},
        {"switch", SWITCH}, {"drop_owned", DROP_OWNED}, {"string", STRING},
        {"borrow_local", BORROW_LOCAL}, {"load_ref", LOAD_REF},
        {"store_ref", STORE_REF}, {"take_owned", TAKE_OWNED},
        {"read_owned", READ_OWNED}, {"neg", NEG}, {"not", NOT},
        {"add", BINARY}, {"sub", BINARY}, {"mul", BINARY}, {"div", BINARY},
        {"rem", BINARY}, {"eq", EQUALITY}, {"ne", EQUALITY}, {"lt", RELATIONAL},
        {"le", RELATIONAL}, {"gt", RELATIONAL}, {"ge", RELATIONAL},
        {"and", BITWISE}, {"or", BITWISE}, {"xor", BITWISE}, {"shl", BITWISE}, {"shr", BITWISE},
        {"owned_vec", OWNED_VEC}, {"owned_collection", OWNED_COLLECTION}, {"_", UNDERSCORE},
        {"release", RELEASE}, {"to_float", CONVERT}, {"to_int", CONVERT},
        {"str_from_bytes", FROM_BYTES},
        {"record_set", HOLDS}, {"record_get", HOLDS}, {"option_some", HOLDS}, {"option_payload", HOLDS},
        {"result_ok", HOLDS}, {"result_payload", HOLDS}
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

/* Compact storage for the current rite. The high bit records a definition. */
int64_t bootstrap_slot_reset(int64_t table, int64_t count) {
    if (table < 0 || table > 1 || count < 0 || (uint64_t)count > SIZE_MAX) return 0;
    size_t capacity = slot_capacity[table];
    if (capacity < (size_t)count) {
        capacity = capacity ? capacity : 16;
        while (capacity < (size_t)count) {
            if (capacity > SIZE_MAX / sizeof(*slots[table]) / 2) return 0;
            capacity *= 2;
        }
        uint16_t *expanded = realloc(slots[table], capacity * sizeof(*expanded));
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
        value < 0 || value > UINT16_MAX) return 0;
    slots[table][index] = (uint16_t)value;
    return 1;
}

/* MIR v1 has a finite tissue grammar. Encode its identity without interning
 * input strings. The first six values are also used by main.nc. */
enum tissue {
    VOID = 1, INT, BOOL, FLOAT, CHAR, STR, RECORD, LOCAL_RECORD, OPTION, RESULT,
    HANDLE, STR_VEC, BOOL_VEC, FLOAT_VEC, CHAR_VEC, RECORD_VEC, OPTION_VEC, RESULT_VEC,
    MAP, SET, QUEUE,
    MUT_INT_REF, MUT_BOOL_REF, MUT_FLOAT_REF, MUT_CHAR_REF, MUT_STR_REF, MUT_RECORD_REF,
    OWNED_INT, OWNED_BOOL, OWNED_FLOAT, OWNED_CHAR, OWNED_STR, OWNED_RECORD,
    OWNED_OPTION, OWNED_RESULT, OWNED_VEC_TAG, OWNED_STR_VEC, OWNED_BOOL_VEC,
    OWNED_FLOAT_VEC, OWNED_CHAR_VEC, OWNED_RECORD_VEC, OWNED_OPTION_VEC, OWNED_RESULT_VEC,
    TISSUE_STRIDE = 64, TYPED_SET = 64, TYPED_QUEUE = 128, TYPED_MAP = 192,
    OWNED_COLLECTION_FLAG = 1024, REFERENCE_FLAG = 2048,
    TISSUE_MAX = REFERENCE_FLAG + OWNED_COLLECTION_FLAG + TYPED_MAP + STR * TISSUE_STRIDE + RESULT
};

_Static_assert(OWNED_RESULT_VEC < TISSUE_STRIDE, "simple tags must fit the tissue stride");
_Static_assert(OWNED_COLLECTION_FLAG + TYPED_MAP + STR * TISSUE_STRIDE + RESULT < REFERENCE_FLAG,
               "owned tags must fit below the reference flag");
_Static_assert(TISSUE_MAX < (UINT16_MAX / 2 + 1), "reserve the high bit for definitions");

static int compare_switch_keys(const void *left, const void *right) {
    int64_t first = *(const int64_t *)left, second = *(const int64_t *)right;
    return (first > second) - (first < second);
}

int64_t bootstrap_switch_keys(int64_t type) {
    size_t count = (field_count - 3) / 2;
    if (count == 0) return 1;
    int64_t *keys = malloc(count * sizeof(*keys));
    if (!keys) return -1;
    for (size_t i = 0; i < count; ++i) {
        if (!bootstrap_parse_int((int64_t)(3 + i * 2), -1) ||
            (type == BOOL && number != 0 && number != 1)) {
            free(keys);
            return 0;
        }
        keys[i] = number;
    }
    qsort(keys, count, sizeof(*keys), compare_switch_keys);
    int64_t valid = 1;
    for (size_t i = 1; i < count; ++i) {
        if (keys[i - 1] == keys[i]) {
            valid = 0;
            break;
        }
    }
    free(keys);
    return valid;
}

static enum tissue simple_tissue(const char *word, size_t length) {
    static const char *const names[] = {
        [VOID] = "void", [INT] = "int", [BOOL] = "bool", [FLOAT] = "float",
        [CHAR] = "char", [STR] = "str", [RECORD] = "record", [LOCAL_RECORD] = "local_record",
        [OPTION] = "option", [RESULT] = "result", [HANDLE] = "handle",
        [STR_VEC] = "str_vec", [BOOL_VEC] = "bool_vec", [FLOAT_VEC] = "float_vec",
        [CHAR_VEC] = "char_vec", [RECORD_VEC] = "record_vec", [OPTION_VEC] = "option_vec",
        [RESULT_VEC] = "result_vec", [MAP] = "map", [SET] = "set", [QUEUE] = "queue",
        [MUT_INT_REF] = "mut_int_ref", [MUT_BOOL_REF] = "mut_bool_ref",
        [MUT_FLOAT_REF] = "mut_float_ref", [MUT_CHAR_REF] = "mut_char_ref",
        [MUT_STR_REF] = "mut_str_ref", [MUT_RECORD_REF] = "mut_record_ref",
        [OWNED_INT] = "owned_int", [OWNED_BOOL] = "owned_bool", [OWNED_FLOAT] = "owned_float",
        [OWNED_CHAR] = "owned_char", [OWNED_STR] = "owned_str", [OWNED_RECORD] = "owned_record",
        [OWNED_OPTION] = "owned_option", [OWNED_RESULT] = "owned_result",
        [OWNED_VEC_TAG] = "owned_vec", [OWNED_STR_VEC] = "owned_str_vec",
        [OWNED_BOOL_VEC] = "owned_bool_vec", [OWNED_FLOAT_VEC] = "owned_float_vec",
        [OWNED_CHAR_VEC] = "owned_char_vec", [OWNED_RECORD_VEC] = "owned_record_vec",
        [OWNED_OPTION_VEC] = "owned_option_vec", [OWNED_RESULT_VEC] = "owned_result_vec"
    };
    for (size_t i = VOID; i < sizeof(names) / sizeof(*names); ++i) {
        if (strncmp(names[i], word, length) == 0 && names[i][length] == '\0') return (enum tissue)i;
    }
    return 0;
}

static bool hash_key(enum tissue tag) {
    return tag == INT || tag == BOOL || tag == CHAR || tag == STR;
}

static bool collection_value(enum tissue tag) {
    return hash_key(tag) || tag == FLOAT || tag == RECORD || tag == OPTION || tag == RESULT;
}

static int tissue_tag(const char *word) {
    if (strncmp(word, "map:", 4) == 0) {
        const char *key = word + 4;
        const char *value = strchr(key, ':');
        if (!value) return 0;
        enum tissue key_tag = simple_tissue(key, (size_t)(value - key));
        enum tissue value_tag = simple_tissue(value + 1, strlen(value + 1));
        return hash_key(key_tag) && collection_value(value_tag)
            ? TYPED_MAP + key_tag * TISSUE_STRIDE + value_tag : 0;
    }
    if (strncmp(word, "set:", 4) == 0) {
        enum tissue key = simple_tissue(word + 4, strlen(word + 4));
        return hash_key(key) ? TYPED_SET + key : 0;
    }
    if (strncmp(word, "queue:", 6) == 0) {
        enum tissue value = simple_tissue(word + 6, strlen(word + 6));
        if (value == INT) return QUEUE;
        return collection_value(value) ? TYPED_QUEUE + value : 0;
    }
    return simple_tissue(word, strlen(word));
}

static int64_t vector_element(int64_t tag) {
    switch (tag) {
        case HANDLE: return INT;
        case STR_VEC: return STR;
        case BOOL_VEC: return BOOL;
        case FLOAT_VEC: return FLOAT;
        case CHAR_VEC: return CHAR;
        case RECORD_VEC: return RECORD;
        case OPTION_VEC: return OPTION;
        case RESULT_VEC: return RESULT;
        default: return 0;
    }
}

static bool map_kind(int64_t tag) {
    return tag == MAP || (tag >= TYPED_MAP && tag < OWNED_COLLECTION_FLAG);
}

static bool set_kind(int64_t tag) {
    return tag == SET || (tag >= TYPED_SET && tag < TYPED_QUEUE);
}

static bool queue_kind(int64_t tag) {
    return tag == QUEUE || (tag >= TYPED_QUEUE && tag < TYPED_MAP);
}

static bool collection_kind(int64_t tag) {
    return map_kind(tag) || set_kind(tag) || queue_kind(tag);
}

static int64_t key_tissue(int64_t tag) {
    if (map_kind(tag)) return tag == MAP ? STR : (tag - TYPED_MAP) / TISSUE_STRIDE;
    if (set_kind(tag)) return tag == SET ? INT : tag - TYPED_SET;
    return 0;
}

/* The runtime keeps a set as a map to integers. */
static int64_t value_tissue(int64_t tag) {
    if (map_kind(tag)) return tag == MAP ? INT : tag % TISSUE_STRIDE;
    if (queue_kind(tag)) return tag == QUEUE ? INT : tag - TYPED_QUEUE;
    return set_kind(tag) ? INT : vector_element(tag);
}

static int unreferenced_tag(const char *word) {
    if (strncmp(word, "owned:", 6) == 0) {
        int payload = tissue_tag(word + 6);
        return collection_kind(payload) ? payload + OWNED_COLLECTION_FLAG : 0;
    }
    return tissue_tag(word);
}

static const uint16_t referents[] = {
    [MUT_INT_REF] = INT, [MUT_BOOL_REF] = BOOL, [MUT_FLOAT_REF] = FLOAT,
    [MUT_CHAR_REF] = CHAR, [MUT_STR_REF] = STR, [MUT_RECORD_REF] = RECORD
};

int64_t bootstrap_referent(int64_t tag) {
    if (tag >= REFERENCE_FLAG && tag <= TISSUE_MAX) return tag - REFERENCE_FLAG;
    return tag >= 0 && (uint64_t)tag < sizeof(referents) / sizeof(*referents) ? referents[tag] : 0;
}

int64_t bootstrap_owned_payload(int64_t tag) {
    static const uint16_t payloads[] = {
        [OWNED_INT] = INT, [OWNED_BOOL] = BOOL, [OWNED_FLOAT] = FLOAT, [OWNED_CHAR] = CHAR,
        [OWNED_STR] = STR, [OWNED_RECORD] = RECORD, [OWNED_OPTION] = OPTION, [OWNED_RESULT] = RESULT,
        [OWNED_VEC_TAG] = HANDLE, [OWNED_STR_VEC] = STR_VEC, [OWNED_BOOL_VEC] = BOOL_VEC,
        [OWNED_FLOAT_VEC] = FLOAT_VEC, [OWNED_CHAR_VEC] = CHAR_VEC, [OWNED_RECORD_VEC] = RECORD_VEC,
        [OWNED_OPTION_VEC] = OPTION_VEC, [OWNED_RESULT_VEC] = RESULT_VEC
    };
    if (tag >= REFERENCE_FLAG) return 0;
    if (tag >= OWNED_COLLECTION_FLAG) return tag - OWNED_COLLECTION_FLAG;
    return tag >= 0 && (uint64_t)tag < sizeof(payloads) / sizeof(*payloads) ? payloads[tag] : 0;
}

/* A collection, or the slot of an owned collection, is referenced by adding
 * a flag to its tag. Scalars, strings and records have their own spelling. */
int64_t bootstrap_reference_for(int64_t tag) {
    for (int i = MUT_INT_REF; i <= MUT_RECORD_REF; ++i) {
        if (referents[i] == tag) return i;
    }
    int64_t payload = bootstrap_owned_payload(tag);
    int64_t value = payload ? payload : tag;
    return vector_element(value) || collection_kind(value) ? tag + REFERENCE_FLAG : 0;
}

int64_t bootstrap_tissue(int64_t index) {
    const char *word = field(index);
    if (strncmp(word, "mut_ref:", 8) != 0) return unreferenced_tag(word);
    int64_t reference = bootstrap_reference_for(unreferenced_tag(word + 8));
    return reference >= REFERENCE_FLAG ? reference : 0;
}

/* A vector, map or queue whose elements are collections. */
int64_t bootstrap_nested(int64_t index) {
    static const char vector[] = "collection_vec", value[] = ":collection";
    const char *word = field(index);
    size_t length = strlen(word);
    return (length >= sizeof(vector) - 1 && strcmp(word + length - (sizeof(vector) - 1), vector) == 0) ||
           (length >= sizeof(value) - 1 && strcmp(word + length - (sizeof(value) - 1), value) == 0);
}

/* Values with a reference count in the native runtime. */
int64_t bootstrap_counted(int64_t tag) {
    return tag == STR || tag == RECORD || tag == LOCAL_RECORD || tag == OPTION || tag == RESULT ||
           vector_element(tag) || collection_kind(tag);
}

/* Intrinsic signatures use the same tissue IDs as direct calls. A pattern
 * above TISSUE_MAX can depend on the receiver or admit a family of tissues. */
enum pattern {
    DISPLAYABLE = TISSUE_MAX + 1, SAME, NATIVE_PAYLOAD, RECORD_KIND, RECORD_FIELD,
    BITS, AGGREGATE, VECTOR_KIND, TYPED_VECTOR_KIND, MAP_KIND, SET_KIND, QUEUE_KIND,
    COLLECTION_KIND, OWNED_VECTOR_KIND, OWNED_COLLECTION_KIND, OWNER_OF_INPUT,
    VECTOR_ELEMENT, MAP_KEY, MAP_VALUE, SET_ELEMENT, QUEUE_ELEMENT
};

enum call_form { INTRINSIC_CALL, OWNED_COLLECTION_CALL, OWNED_VECTOR_CALL };

static bool matches_tissue(int pattern, int64_t tag, int64_t input) {
    switch (pattern) {
        case DISPLAYABLE: return tag >= INT && tag <= STR;
        case SAME: return tag == input;
        case NATIVE_PAYLOAD: return collection_value(tag);
        case RECORD_KIND: return tag == RECORD || tag == LOCAL_RECORD;
        case RECORD_FIELD:
            return collection_value(tag) || (input == LOCAL_RECORD && bootstrap_referent(tag));
        case BITS: return tag >= INT && tag < STR;
        case AGGREGATE: return tag == RECORD || tag == OPTION || tag == RESULT;
        case VECTOR_KIND: return vector_element(tag) != 0;
        case TYPED_VECTOR_KIND: return tag >= BOOL_VEC && tag <= RESULT_VEC;
        case MAP_KIND: return map_kind(tag);
        case SET_KIND: return set_kind(tag);
        case QUEUE_KIND: return queue_kind(tag);
        case COLLECTION_KIND: return collection_kind(tag);
        case OWNED_VECTOR_KIND: return vector_element(bootstrap_owned_payload(tag)) != 0;
        case OWNED_COLLECTION_KIND: return collection_kind(bootstrap_owned_payload(tag));
        case OWNER_OF_INPUT: return bootstrap_owned_payload(tag) == input;
        case VECTOR_ELEMENT: return tag == value_tissue(input);
        case MAP_KEY: return tag == key_tissue(input);
        case MAP_VALUE: return tag == value_tissue(input);
        case SET_ELEMENT: return tag == key_tissue(input);
        case QUEUE_ELEMENT: return tag == value_tissue(input);
        default: return pattern == tag;
    }
}

int64_t bootstrap_check_intrinsic(int64_t form, int64_t field_index, int64_t result,
                                  int64_t first, int64_t second, int64_t third) {
    /* A row spells result, then up to three inputs. VOID is an absent slot.
     * Collection operations are shared by ordinary and owned receivers. */
    static const struct {
        const char *name;
        uint8_t forms;
        uint16_t result, first, second, third;
    } signatures[] = {
#define CALL_ONLY (1 << INTRINSIC_CALL)
#define COLLECTION (CALL_ONLY | (1 << OWNED_COLLECTION_CALL))
#define VECTOR (1 << OWNED_VECTOR_CALL)
#define SIG(name, result, first, second, third) {name, CALL_ONLY, result, first, second, third}
        SIG("println", VOID, DISPLAYABLE, VOID, VOID),
        SIG("eprintln", VOID, STR, VOID, VOID),
        SIG("print", VOID, STR, VOID, VOID),
        SIG("display", STR, DISPLAYABLE, VOID, VOID),
        SIG("assert_eq", VOID, DISPLAYABLE, SAME, VOID),
        SIG("str_concat", STR, STR, STR, VOID),
        SIG("str_uppercase", STR, STR, VOID, VOID),
        SIG("str_len", INT, STR, VOID, VOID),
        SIG("str_trim", STR, STR, VOID, VOID),
        SIG("str_slice", OPTION, STR, INT, INT),
        SIG("str_parse", OPTION, STR, VOID, VOID),
        SIG("str_split", STR_VEC, STR, STR, VOID),
        SIG("str_byte_at", OPTION, STR, INT, VOID),
        SIG("format_join", STR, STR_VEC, VOID, VOID),
        SIG("result_ok", RESULT, NATIVE_PAYLOAD, VOID, VOID),
        SIG("result_ok_str", RESULT, STR, VOID, VOID),
        SIG("result_err", RESULT, STR, VOID, VOID),
        SIG("result_is_ok", BOOL, RESULT, VOID, VOID),
        SIG("result_int", INT, RESULT, VOID, VOID),
        SIG("result_payload", NATIVE_PAYLOAD, RESULT, VOID, VOID),
        SIG("result_str", STR, RESULT, VOID, VOID),
        SIG("result_error", STR, RESULT, VOID, VOID),
        SIG("read_to_string", RESULT, STR, VOID, VOID),
        SIG("read_line", RESULT, VOID, VOID, VOID),
        SIG("read_all", RESULT, VOID, VOID, VOID),
        SIG("args", STR_VEC, VOID, VOID, VOID),
        SIG("write", RESULT, STR, STR, VOID),
        SIG("write_bytes", RESULT, STR, HANDLE, VOID),
        SIG("read_bytes", RESULT, STR, HANDLE, VOID),
        SIG("own_str", OWNED_STR, STR, VOID, VOID),
        SIG("own_vector", OWNER_OF_INPUT, VECTOR_KIND, VOID, VOID),
        SIG("own_vector", OWNED_VECTOR_KIND, VOID, VOID, VOID),
        SIG("own_collection", OWNER_OF_INPUT, COLLECTION_KIND, VOID, VOID),
        SIG("own_collection", OWNED_COLLECTION_KIND, VOID, VOID, VOID),
        SIG("own_aggregate", OWNER_OF_INPUT, AGGREGATE, VOID, VOID),
        SIG("own_bits", OWNER_OF_INPUT, BITS, VOID, VOID),
        SIG("vec_new", HANDLE, VOID, VOID, VOID),
        SIG("vec_push", VOID, HANDLE, INT, VOID),
        SIG("vec_get", OPTION, HANDLE, INT, VOID),
        SIG("vec_pop", OPTION, HANDLE, VOID, VOID),
        SIG("vec_set", VOID, HANDLE, INT, INT),
        SIG("len", INT, HANDLE, VOID, VOID),
        SIG("index", INT, HANDLE, INT, VOID),
        SIG("str_vec_new", STR_VEC, VOID, VOID, VOID),
        SIG("str_vec_push", VOID, STR_VEC, STR, VOID),
        SIG("str_vec_get", OPTION, STR_VEC, INT, VOID),
        SIG("str_vec_pop", OPTION, STR_VEC, VOID, VOID),
        SIG("str_vec_len", INT, STR_VEC, VOID, VOID),
        SIG("str_vec_index", STR, STR_VEC, INT, VOID),
        SIG("str_vec_set", VOID, STR_VEC, INT, STR),
        SIG("typed_vec_new", TYPED_VECTOR_KIND, VOID, VOID, VOID),
        SIG("typed_vec_push", VOID, TYPED_VECTOR_KIND, VECTOR_ELEMENT, VOID),
        SIG("typed_vec_get", OPTION, TYPED_VECTOR_KIND, INT, VOID),
        SIG("typed_vec_pop", OPTION, TYPED_VECTOR_KIND, VOID, VOID),
        SIG("typed_vec_len", INT, TYPED_VECTOR_KIND, VOID, VOID),
        SIG("typed_vec_index", VECTOR_ELEMENT, TYPED_VECTOR_KIND, INT, VOID),
        SIG("typed_vec_set", VOID, TYPED_VECTOR_KIND, INT, VECTOR_ELEMENT),
        SIG("record_new", RECORD_KIND, INT, VOID, VOID),
        SIG("record_set", VOID, RECORD_KIND, INT, RECORD_FIELD),
        SIG("record_get", RECORD_FIELD, RECORD_KIND, INT, VOID),
        SIG("map_new", MAP_KIND, VOID, VOID, VOID),
        {"map_insert", COLLECTION, VOID, MAP_KIND, MAP_KEY, MAP_VALUE},
        {"map_get", COLLECTION, OPTION, MAP_KIND, MAP_KEY, VOID},
        {"map_len", COLLECTION, INT, MAP_KIND, VOID, VOID},
        SIG("set_new", SET_KIND, VOID, VOID, VOID),
        {"set_insert", COLLECTION, BOOL, SET_KIND, SET_ELEMENT, VOID},
        {"set_contains", COLLECTION, BOOL, SET_KIND, SET_ELEMENT, VOID},
        {"set_len", COLLECTION, INT, SET_KIND, VOID, VOID},
        SIG("queue_new", QUEUE_KIND, VOID, VOID, VOID),
        {"queue_push", COLLECTION, VOID, QUEUE_KIND, QUEUE_ELEMENT, VOID},
        {"queue_pop", COLLECTION, OPTION, QUEUE_KIND, VOID, VOID},
        {"queue_peek", COLLECTION, OPTION, QUEUE_KIND, VOID, VOID},
        {"queue_len", COLLECTION, INT, QUEUE_KIND, VOID, VOID},
        SIG("option_some", OPTION, NATIVE_PAYLOAD, VOID, VOID),
        SIG("option_none", OPTION, VOID, VOID, VOID),
        SIG("option_is_some", BOOL, OPTION, VOID, VOID),
        SIG("option_int", INT, OPTION, VOID, VOID),
        SIG("option_payload", NATIVE_PAYLOAD, OPTION, VOID, VOID),
        {"len", VECTOR, INT, VECTOR_KIND, VOID, VOID},
        {"index", VECTOR, VECTOR_ELEMENT, VECTOR_KIND, INT, VOID},
        {"get", VECTOR, OPTION, VECTOR_KIND, INT, VOID},
        {"push", VECTOR, VOID, VECTOR_KIND, VECTOR_ELEMENT, VOID},
        {"pop", VECTOR, OPTION, VECTOR_KIND, VOID, VOID},
        {"set", VECTOR, VOID, VECTOR_KIND, INT, VECTOR_ELEMENT},
#undef SIG
#undef VECTOR
#undef COLLECTION
#undef CALL_ONLY
    };
    if (form < INTRINSIC_CALL || form > OWNED_VECTOR_CALL) return 0;
    const char *name = field(field_index);
    for (size_t i = 0; i < sizeof(signatures) / sizeof(*signatures); ++i) {
        if ((signatures[i].forms & (1 << form)) && strcmp(name, signatures[i].name) == 0 &&
            matches_tissue(signatures[i].first, first, first) &&
            matches_tissue(signatures[i].second, second, first) &&
            matches_tissue(signatures[i].third, third, first) &&
            matches_tissue(signatures[i].result, result, first)) return 1;
    }
    return 0;
}

int64_t bootstrap_record_op(int64_t index) {
    const char *word = field(index);
    if (strcmp(word, "record_set") == 0) return 1;
    if (strcmp(word, "record_get") == 0) return 2;
    return 0;
}

static int hex_digit(unsigned char byte) {
    if (byte >= '0' && byte <= '9') return byte - '0';
    if (byte >= 'a' && byte <= 'f') return byte - 'a' + 10;
    if (byte >= 'A' && byte <= 'F') return byte - 'A' + 10;
    return -1;
}

static bool hex_value(const char *word, size_t max_digits, uint64_t *scalar) {
    size_t digits = 0;
    uint64_t value = 0;
    while (*word) {
        int digit = hex_digit((unsigned char)*word++);
        if (digit < 0 || ++digits > max_digits) return false;
        value = value * 16 + (unsigned)digit;
    }
    if (scalar) *scalar = value;
    return digits != 0;
}

/* Consume the literal token in the current line buffer. Other fields keep
 * their positions. The source is read again for code generation. */
static int64_t decode_string(void) {
    if (field_count != 5) return -1;
    unsigned char *token = (unsigned char *)line + fields[4];
    if (*token != '-') return -1;
    size_t count = 0;
    for (const unsigned char *hex = token + 1; *hex; hex += 2) {
        int high = hex_digit(hex[0]), low = hex_digit(hex[1]);
        if (high < 0 || low < 0) return -1;
        token[count++] = (unsigned char)(high * 16 + low);
    }
    return utf8(token, count, true) ? (int64_t)count : -1;
}

int64_t bootstrap_string_valid(void) {
    return decode_string() >= 0;
}

static bool temporary(const char *word) {
    if (*word < '0' || *word > '9') return false;
    errno = 0;
    char *end;
    intmax_t parsed = strtoimax(word, &end, 10);
    if (errno == ERANGE || *end || parsed >= INT64_MAX) return false;
    number = (int64_t)parsed;
    return true;
}

/* `*%N` names the owner in the slot that a reference points at. */
int64_t bootstrap_through(int64_t index) {
    const char *word = field(index);
    return strncmp(word, "*%", 2) == 0 && temporary(word + 2);
}

/* Negative tags distinguish temporary references from literal tissues. */
int64_t bootstrap_operand(int64_t index) {
    const char *word = field(index);
    if (*word == '%') return temporary(word + 1) ? -1 : 0;
    if (strcmp(word, "true") == 0 || strcmp(word, "false") == 0) return BOOL;
    if (strncmp(word, "f64:", 4) == 0) return hex_value(word + 4, 16, NULL) ? FLOAT : 0;
    if (strncmp(word, "char:", 5) == 0) {
        uint64_t scalar;
        if (!hex_value(word + 5, 8, &scalar) || scalar > 0x10ffff ||
            (scalar >= 0xd800 && scalar <= 0xdfff)) return 0;
        return CHAR;
    }
    return bootstrap_parse_int(index, -1) ? INT : 0;
}

/* Sorted descriptors plus a packed vector of return and parameter tags. */
struct signature {
    int64_t symbol;
    uint32_t offset;
    uint32_t parameters;
};

static struct signature *signatures;
static size_t signature_count;
static size_t signature_capacity;
static uint16_t *signature_tags;
static size_t tag_count;
static size_t tag_capacity;
static const struct signature *selected;

int64_t bootstrap_add_signature(int64_t symbol, int64_t parameters, int64_t result) {
    if (symbol < 0 || parameters < 0 || (uint64_t)parameters > slot_count[0] ||
        result < 1 || result > TISSUE_MAX ||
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
            if (capacity > SIZE_MAX / sizeof(*signature_tags) / 2) return 0;
            capacity *= 2;
        }
        uint16_t *expanded = realloc(signature_tags, capacity * sizeof(*expanded));
        if (!expanded) return 0;
        signature_tags = expanded;
        tag_capacity = capacity;
    }
    signatures[signature_count++] = (struct signature){symbol, (uint32_t)tag_count, (uint32_t)parameters};
    signature_tags[tag_count++] = (uint16_t)result;
    if (parameters) memcpy(signature_tags + tag_count, slots[0], (size_t)parameters * sizeof(*signature_tags));
    tag_count = needed;
    return 1;
}

static int compare_signatures(const void *left, const void *right) {
    int64_t a = ((const struct signature *)left)->symbol;
    int64_t b = ((const struct signature *)right)->symbol;
    return (a > b) - (a < b);
}

int64_t bootstrap_sort_signatures(void) {
    /* Ordered input needs no sort or libc sort scratch. */
    size_t i = 1;
    for (; i < signature_count; ++i) {
        if (signatures[i - 1].symbol == signatures[i].symbol) return signatures[i].symbol;
        if (signatures[i - 1].symbol > signatures[i].symbol) break;
    }
    if (i >= signature_count) return -1;

    qsort(signatures, signature_count, sizeof(*signatures), compare_signatures);
    for (i = 1; i < signature_count; ++i) {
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

/* Keep only parameter-origin bits, reverse call edges, and source positions.
 * The caller worklist replays one rite at a time when a callee gains a fact. */
struct borrow_rite {
    int64_t symbol;
    int64_t line, offset;
    size_t callers, next;
    uint32_t parameters;
    bool queued;
    unsigned char *origins;
};

struct borrow_caller {
    size_t rite, next;
};

static struct borrow_rite *borrow_rites;
static unsigned char *borrow_origins;
static size_t borrow_count;
static struct borrow_caller *borrow_callers;
static size_t caller_count, caller_capacity;
static size_t borrow_current, borrow_callee;
static size_t borrow_head = SIZE_MAX, borrow_tail = SIZE_MAX;
static bool borrow_replaying;

int64_t bootstrap_borrow_index(void) {
    size_t origin_bytes = 0;
    for (size_t i = 0; i < signature_count; ++i) {
        if (signature_tags[signatures[i].offset] != LOCAL_RECORD &&
            !bootstrap_referent(signature_tags[signatures[i].offset])) continue;
        ++borrow_count;
        origin_bytes += ((uint64_t)signatures[i].parameters + 7) / 8;
    }
    if (!borrow_count) return 1;
    borrow_rites = calloc(borrow_count, sizeof(*borrow_rites));
    if (!borrow_rites) return 0;
    if (origin_bytes) {
        borrow_origins = calloc(origin_bytes, 1);
        if (!borrow_origins) return 0;
    }
    size_t index = 0, origin_offset = 0;
    for (size_t i = 0; i < signature_count; ++i) {
        const struct signature *signature = &signatures[i];
        if (signature_tags[signature->offset] != LOCAL_RECORD &&
            !bootstrap_referent(signature_tags[signature->offset])) continue;
        struct borrow_rite *rite = &borrow_rites[index++];
        rite->symbol = signature->symbol;
        rite->parameters = signature->parameters;
        rite->callers = SIZE_MAX;
        if (rite->parameters) {
            rite->origins = borrow_origins + origin_offset;
            origin_offset += ((uint64_t)rite->parameters + 7) / 8;
        }
    }
    return 1;
}

static size_t borrow_lookup(int64_t symbol) {
    size_t low = 0, high = borrow_count;
    while (low < high) {
        size_t mid = low + (high - low) / 2;
        if (borrow_rites[mid].symbol < symbol) low = mid + 1;
        else high = mid;
    }
    return low < borrow_count && borrow_rites[low].symbol == symbol ? low : SIZE_MAX;
}

int64_t bootstrap_borrow_begin(int64_t symbol, int64_t source_line) {
    borrow_current = borrow_lookup(symbol);
    if (borrow_current == SIZE_MAX) return 0;
    struct borrow_rite *rite = &borrow_rites[borrow_current];
    rite->line = source_line;
    rite->offset = line_offset;
    return 1;
}

int64_t bootstrap_borrow_call(int64_t symbol) {
    borrow_callee = borrow_lookup(symbol);
    if (borrow_callee == SIZE_MAX) return 0;
    if (borrow_replaying) return 1;
    struct borrow_rite *callee = &borrow_rites[borrow_callee];
    if (callee->callers != SIZE_MAX && borrow_callers[callee->callers].rite == borrow_current) return 1;
    if (caller_count == caller_capacity) {
        if (caller_capacity > SIZE_MAX / sizeof(*borrow_callers) / 2) return 0;
        size_t capacity = caller_capacity ? caller_capacity * 2 : 64;
        struct borrow_caller *expanded = realloc(borrow_callers, capacity * sizeof(*expanded));
        if (!expanded) return 0;
        borrow_callers = expanded;
        caller_capacity = capacity;
    }
    borrow_callers[caller_count] = (struct borrow_caller){borrow_current, callee->callers};
    callee->callers = caller_count++;
    return 1;
}

int64_t bootstrap_borrow_argument(int64_t parameter) {
    const struct borrow_rite *rite = &borrow_rites[borrow_callee];
    return parameter >= 0 && (uint64_t)parameter < rite->parameters &&
           (rite->origins[parameter / 8] & (1u << (parameter % 8)));
}

void bootstrap_borrow_add_origin(int64_t parameter) {
    struct borrow_rite *rite = &borrow_rites[borrow_current];
    if (parameter < 0 || (uint64_t)parameter >= rite->parameters) abort();
    unsigned char mask = (unsigned char)(1u << (parameter % 8));
    if (rite->origins[parameter / 8] & mask) return;
    rite->origins[parameter / 8] |= mask;
    for (size_t i = rite->callers; i != SIZE_MAX; i = borrow_callers[i].next) {
        size_t index = borrow_callers[i].rite;
        struct borrow_rite *caller = &borrow_rites[index];
        if (caller->queued) continue;
        caller->queued = true;
        caller->next = SIZE_MAX;
        if (borrow_tail == SIZE_MAX) borrow_head = index;
        else borrow_rites[borrow_tail].next = index;
        borrow_tail = index;
    }
}

int64_t bootstrap_borrow_next(void) {
    borrow_replaying = true;
    if (borrow_head == SIZE_MAX) return 0;
    borrow_current = borrow_head;
    struct borrow_rite *rite = &borrow_rites[borrow_current];
    borrow_head = rite->next;
    if (borrow_head == SIZE_MAX) borrow_tail = SIZE_MAX;
    rite->queued = false;
    if (fseeko(input, rite->offset, SEEK_SET) != 0) return -1;
    next_offset = rite->offset;
    return rite->line;
}


/* C11 bootstrap backend. Every output carries a copy of the native runtime, so
 * it needs only a C compiler. Generated source is staged until every rite has
 * been lowered successfully.
 *
 * Each counted local and temporary owns one reference and each `~` slot owns
 * its allocation. Slots start null; every return passes through one cleanup. */
static FILE *generated;
static char *import_name;
static size_t import_capacity;
static bool import_name_valid;
static int64_t entry_symbol = -1, entry_result, emit_return_type;
static size_t emit_counted, emit_owned;
static bool emit_leaves;

int64_t bootstrap_emit_requested(void) {
    return enabled("NECROSIS_BOOTSTRAP_EMIT_C");
}

static bool scalar_c(int64_t tag) {
    return tag == INT || tag == BOOL || tag == FLOAT || tag == CHAR;
}

/* Scalars keep their bits. Native handles and owners are untyped pointers. */
static const char *c_slot_type(int64_t tag) {
    if (scalar_c(tag)) return "uint64_t";
    int64_t referent = bootstrap_referent(tag);
    if (!referent) return "void *";
    return scalar_c(referent) ? "uint64_t *" : "void **";
}

static void emit_parameters(const uint16_t *types, uint32_t parameters, bool named) {
    if (parameters == 0) fputs("void", generated);
    for (uint32_t i = 0; i < parameters; ++i) {
        if (i) fputs(", ", generated);
        fputs(c_slot_type(types[i]), generated);
        if (named) fprintf(generated, " l%u", i);
    }
}

static void emit_rite_head(int64_t symbol, int64_t result) {
    fprintf(generated, "static %s necrosis_bootstrap_rite_%" PRId64 "(",
            result == VOID ? "void" : c_slot_type(result), symbol);
}

int64_t bootstrap_emit_begin(void) {
    generated = tmpfile();
    if (!generated) return 0;
    fputs(
        "#include <errno.h>\n#include <float.h>\n#include <inttypes.h>\n#include <math.h>\n"
        "#include <stddef.h>\n#include <stdint.h>\n#include <stdio.h>\n#include <stdlib.h>\n#include <string.h>\n"
        "#ifdef __APPLE__\n"
        "#define NECROSIS_BOOTSTRAP_C_PREFIX \"_\"\n"
        "#else\n"
        "#define NECROSIS_BOOTSTRAP_C_PREFIX \"\"\n"
        "#endif\n"
        "#pragma STDC FP_CONTRACT OFF\n"
        "_Static_assert(sizeof(double) == sizeof(uint64_t) && FLT_RADIX == 2 &&\n"
        "               DBL_MANT_DIG == 53 && DBL_MAX_EXP == 1024, \"binary64 double required\");\n",
        generated);
    for (size_t i = 0; i < sizeof(runtime_lines) / sizeof(*runtime_lines); ++i) {
        fputs(runtime_lines[i], generated);
        fputc('\n', generated);
    }
    fputs(
        "static inline int64_t necrosis_bootstrap_signed_value(uint64_t bits) {\n"
        "  int64_t value;\n"
        "  memcpy(&value, &bits, sizeof(value));\n"
        "  return value;\n"
        "}\n"
        "static inline uint64_t necrosis_bootstrap_shl(uint64_t bits, uint64_t places) {\n"
        "  return bits << (places & 63);\n"
        "}\n"
        "static inline uint64_t necrosis_bootstrap_shr(uint64_t bits, uint64_t places) {\n"
        "  uint64_t sign = UINT64_C(0) - (bits >> 63);\n"
        "  return ((bits ^ sign) >> (places & 63)) ^ sign;\n"
        "}\n"
        "static inline void *necrosis_bootstrap_hold(const void *handle) {\n"
        "  return (void *)(uintptr_t)handle;\n"
        "}\n"
        "static inline void *necrosis_bootstrap_share(const void *handle) {\n"
        "  necrosis_rt_retain(handle);\n"
        "  return (void *)(uintptr_t)handle;\n"
        "}\n"
        "static inline void necrosis_bootstrap_set(void **slot, const void *handle) {\n"
        "  const void *previous = *slot;\n"
        "  *slot = (void *)(uintptr_t)handle;\n"
        "  necrosis_rt_release(previous);\n"
        "}\n"
        "static inline void *necrosis_bootstrap_take(void **slot) {\n"
        "  void *value = *slot;\n"
        "  *slot = NULL;\n"
        "  return value;\n"
        "}\n"
        "static inline void necrosis_bootstrap_replace(void **slot, void *owner) {\n"
        "  void *previous = *slot;\n"
        "  *slot = owner;\n"
        "  necrosis_rt_drop_owned(previous);\n"
        "}\n", generated);
    for (size_t i = 0; i < signature_count; ++i) {
        const struct signature *sig = &signatures[i];
        emit_rite_head(sig->symbol, signature_tags[sig->offset]);
        emit_parameters(signature_tags + (size_t)sig->offset + 1, sig->parameters, false);
        fputs(");\n", generated);
    }
    return !ferror(generated);
}

int64_t bootstrap_emit_entry_name(void) {
    return field_count == 2 && strcmp(field(1), "main") == 0;
}

static bool c_symbol_start(unsigned char byte) {
    return byte == '_' || (byte >= 'a' && byte <= 'z') || (byte >= 'A' && byte <= 'Z');
}

static bool valid_c_name(const char *name) {
    if (field_count != 2 || !c_symbol_start((unsigned char)*name) ||
        strcmp(name, "main") == 0 || strncmp(name, "necrosis_", 9) == 0) return false;
    for (const unsigned char *byte = (const unsigned char *)name + 1; *byte; ++byte) {
        if (!c_symbol_start(*byte) && (*byte < '0' || *byte > '9')) return false;
    }
    return true;
}

int64_t bootstrap_valid_export_name(void) {
    static const char *const runtime_names[] = {
        "atexit", "calloc", "close", "creat", "exit", "fclose", "ferror", "fmod", "fprintf",
        "fopen", "fputc", "fputs", "fread", "free", "fwrite", "getchar", "getenv",
        "isatty", "malloc", "memchr", "memcmp", "memcpy", "memmove", "memset", "open", "printf",
        "putc", "putchar", "puts", "read", "realloc", "snprintf", "stderr", "stdin",
        "stdout", "strerror", "strlen", "write"
    };
    const char *name = field(1);
    if (!valid_c_name(name) || *name == '_') return 0;
    for (size_t i = 0; i < sizeof(runtime_names) / sizeof(*runtime_names); ++i) {
        if (strcmp(name, runtime_names[i]) == 0) return 0;
    }
    return 1;
}

static char **export_names;
static size_t export_count, export_capacity;

int64_t bootstrap_index_export(void) {
    if (export_count == export_capacity) {
        if (export_capacity > SIZE_MAX / sizeof(*export_names) / 2) return 0;
        size_t capacity = export_capacity ? export_capacity * 2 : 16;
        char **expanded = realloc(export_names, capacity * sizeof(*expanded));
        if (!expanded) return 0;
        export_names = expanded;
        export_capacity = capacity;
    }
    char *name = strdup(field(1));
    if (!name) return 0;
    export_names[export_count++] = name;
    return 1;
}

static int compare_export_names(const void *left, const void *right) {
    return strcmp(*(char *const *)left, *(char *const *)right);
}

int64_t bootstrap_unique_exports(void) {
    if (export_count > 1) qsort(export_names, export_count, sizeof(*export_names), compare_export_names);
    bool unique = true;
    for (size_t i = 1; i < export_count; ++i) {
        if (strcmp(export_names[i - 1], export_names[i]) == 0) unique = false;
    }
    for (size_t i = 0; i < export_count; ++i) free(export_names[i]);
    free(export_names);
    return unique;
}

int64_t bootstrap_capture_import_name(void) {
    const char *name = field(1);
    import_name_valid = valid_c_name(name);
    if (!import_name_valid) return 1;
    size_t length = strlen(name) + 1;
    if (length > import_capacity) {
        char *expanded = realloc(import_name, length);
        if (!expanded) return 0;
        import_name = expanded;
        import_capacity = length;
    }
    memcpy(import_name, name, length);
    import_name_valid = true;
    return 1;
}

static void emit_foreign_parameters(int64_t parameters, bool named) {
    if (parameters == 0) fputs("void", generated);
    for (int64_t i = 0; i < parameters; ++i) {
        if (i) fputs(", ", generated);
        fputs("int64_t", generated);
        if (named) fprintf(generated, " l%" PRId64, i);
    }
}

int64_t bootstrap_emit_import(int64_t symbol, int64_t parameters, int64_t result) {
    if (!import_name_valid) return 0;
    const char *foreign_result = result == VOID ? "void" : "int64_t";
    const char *wrapper_result = result == VOID ? "void" : "uint64_t";
    /* Use separate C identifiers for declarations, so the imported name
     * can coincide with a keyword or a declaration from a system header. */
    fprintf(generated, "extern %s necrosis_bootstrap_import_%" PRId64 "(", foreign_result, symbol);
    emit_foreign_parameters(parameters, false);
    fprintf(generated, ") __asm__(NECROSIS_BOOTSTRAP_C_PREFIX \"%s\");\n", import_name);
    fprintf(generated, "static %s necrosis_bootstrap_rite_%" PRId64 "(", wrapper_result, symbol);
    emit_parameters(slots[0], (uint32_t)parameters, true);
    fputs(result == VOID ? ") {\n  " : ") {\n  return (uint64_t)", generated);
    fprintf(generated, "necrosis_bootstrap_import_%" PRId64 "(", symbol);
    for (int64_t i = 0; i < parameters; ++i) {
        if (i) fputs(", ", generated);
        fprintf(generated, "necrosis_bootstrap_signed_value(l%" PRId64 ")", i);
    }
    fputs(");\n}\n", generated);
    return !ferror(generated);
}

int64_t bootstrap_emit_export(int64_t symbol, int64_t parameters, int64_t result) {
    if (!import_name_valid) return 0;
    const char *type = result == VOID ? "void" : "int64_t";
    fprintf(generated, "%s necrosis_bootstrap_export_%" PRId64 "(", type, symbol);
    emit_foreign_parameters(parameters, false);
    fprintf(generated, ") __asm__(NECROSIS_BOOTSTRAP_C_PREFIX \"%s\");\n", import_name);
    fprintf(generated, "%s necrosis_bootstrap_export_%" PRId64 "(", type, symbol);
    emit_foreign_parameters(parameters, true);
    fputs(result == VOID ? ") {\n  " : ") {\n  return necrosis_bootstrap_signed_value(", generated);
    fprintf(generated, "necrosis_bootstrap_rite_%" PRId64 "(", symbol);
    for (int64_t i = 0; i < parameters; ++i) {
        if (i) fputs(", ", generated);
        fprintf(generated, "(uint64_t)l%" PRId64, i);
    }
    fputs(result == VOID ? ");\n}\n" : "));\n}\n", generated);
    return !ferror(generated);
}

/* A counted temporary whose uses all follow its definition in one block gives
 * up its reference at the last of them, so it needs no cleanup. Any other one
 * holds its reference until it is overwritten or the rite returns. */
static struct lifetime {
    int64_t block;
    int64_t last_use; /* line offset, or -1 once the reference is gone */
    bool ends_early;
} *lifetimes;
static size_t lifetime_capacity;

static bool ends_early(int64_t table, int64_t index) {
    return table == 1 && lifetimes[index].ends_early;
}

/* Reads ahead to the end of the rite, then returns to the current line. */
static bool scan_lifetimes(void) {
    if (slot_count[1] > lifetime_capacity) {
        struct lifetime *expanded = realloc(lifetimes, slot_capacity[1] * sizeof(*expanded));
        if (!expanded) return false;
        lifetimes = expanded;
        lifetime_capacity = slot_capacity[1];
    }
    for (size_t i = 0; i < slot_count[1]; ++i) {
        lifetimes[i] = (struct lifetime){-1, -1, bootstrap_counted(slots[1][i]) != 0};
    }
    int64_t resume = line_offset, block = 0;
    for (; bootstrap_keyword(0) != END; ) {
        int64_t op = bootstrap_keyword(0);
        size_t first = 1;
        if (op == BLOCK) ++block;
        if (op == AT) {
            op = bootstrap_keyword(2);
            first = 3;
        }
        for (size_t i = first; i < field_count; ++i) {
            const char *word = field((int64_t)i);
            if (*word == '*') ++word;
            if (*word != '%' || !temporary(word + 1)) continue;
            struct lifetime *used = &lifetimes[number];
            if (used->block != block) used->ends_early = false;
            used->last_use = line_offset;
        }
        bool defines = first == 3 && op != STORE && op != STORE_REF && op != RELEASE && op != DROP_OWNED;
        if (defines && temporary(field(3))) {
            lifetimes[number].block = block;
            lifetimes[number].last_use = line_offset;
        }
        if (bootstrap_next_line() != 1) return false;
    }
    next_offset = resume;
    return fseeko(input, resume, SEEK_SET) == 0 && bootstrap_next_line() == 1;
}

/* Whether this operand is the only and last use of its temporary. */
static bool last_reference(int64_t index) {
    if (bootstrap_operand(index) >= 0 || !ends_early(1, number) ||
        lifetimes[number].last_use != line_offset) return false;
    size_t uses = 0;
    for (size_t i = 0; i < field_count; ++i) uses += strcmp(field((int64_t)i), field(index)) == 0;
    return uses == 1;
}

static void emit_finished_references(void) {
    for (size_t i = 3; i < field_count; ++i) {
        const char *word = field((int64_t)i);
        if (*word == '%') ++word;
        else if (i != 3) continue;
        if (!temporary(word) || (uint64_t)number >= slot_count[1]) continue;
        if (!ends_early(1, number) || lifetimes[number].last_use != line_offset) continue;
        lifetimes[number].last_use = -1;
        fprintf(generated, "  necrosis_rt_release(t%" PRId64 ");\n", number);
    }
}

/* Counted slots come first, then owners, as necrosis_rt_clean_up expects. */
static void emit_held_slots(void) {
    for (int owned = 0; owned < 2; ++owned) {
        for (size_t table = 0; table < 2; ++table) {
            for (size_t i = 0; i < slot_count[table]; ++i) {
                int64_t tag = slots[table][i];
                if (owned ? bootstrap_owned_payload(tag) != 0
                          : bootstrap_counted(tag) && !ends_early((int64_t)table, (int64_t)i)) {
                    fprintf(generated, "    %c%zu,\n", table ? 't' : 'l', i);
                }
            }
        }
    }
}

int64_t bootstrap_emit_rite(int64_t symbol, int64_t parameters, int64_t result, int64_t is_entry) {
    if (is_entry) {
        if (entry_symbol >= 0 || parameters != 0 ||
            (result != VOID && result != INT && result != RESULT)) return 0;
        entry_symbol = symbol;
        entry_result = result;
    }
    if (!scan_lifetimes()) return 0;
    emit_return_type = result;
    emit_leaves = false;
    emit_counted = emit_owned = 0;
    for (size_t table = 0; table < 2; ++table) {
        for (size_t i = 0; i < slot_count[table]; ++i) {
            if (bootstrap_owned_payload(slots[table][i])) ++emit_owned;
            else if (bootstrap_counted(slots[table][i]) && !ends_early((int64_t)table, (int64_t)i)) ++emit_counted;
        }
    }
    emit_rite_head(symbol, result);
    emit_parameters(slots[0], (uint32_t)parameters, true);
    fputs(") {\n", generated);
    for (size_t table = 0; table < 2; ++table) {
        for (size_t i = table ? 0 : (size_t)parameters; i < slot_count[table]; ++i) {
            int64_t tag = slots[table][i];
            bool held = bootstrap_owned_payload(tag) ||
                        (bootstrap_counted(tag) && !ends_early((int64_t)table, (int64_t)i));
            fprintf(generated, "  %s %c%zu%s;\n", c_slot_type(tag), table ? 't' : 'l', i, held ? " = NULL" : "");
        }
    }
    if (result != VOID && emit_counted + emit_owned) fprintf(generated, "  %s returned;\n", c_slot_type(result));
    /* Callers lend counted arguments. */
    for (size_t i = 0; i < (size_t)parameters; ++i) {
        if (bootstrap_counted(slots[0][i])) fprintf(generated, "  necrosis_rt_retain(l%zu);\n", i);
    }
    return !ferror(generated);
}

void bootstrap_emit_block(int64_t block) {
    if (block != 0) fprintf(generated, "b%" PRId64 ": ;\n", block);
}

static void emit_integer(uint64_t value) {
    fprintf(generated, "UINT64_C(%" PRIu64 ")", value);
}

static void emit_index(const char *prefix, int64_t field_index) {
    if (!bootstrap_parse_int(field_index, -1)) abort();
    fprintf(generated, "%s%" PRId64, prefix, number);
}

/* Starts a write to a slot and returns the text that ends it. A slot that
 * holds a reference or an owner gives up its previous value. */
static const char *emit_destination(int64_t table, int64_t field_index) {
    if (!bootstrap_parse_int(field_index, -1)) abort();
    int64_t tag = bootstrap_slot_get(table, number);
    char prefix = table == 0 ? 'l' : 't';
    if (bootstrap_owned_payload(tag)) {
        fprintf(generated, "necrosis_bootstrap_replace(&%c%" PRId64 ", ", prefix, number);
        return ")";
    }
    if (bootstrap_counted(tag) && ends_early(table, number)) {
        fprintf(generated, "t%" PRId64 " = necrosis_bootstrap_hold(", number);
        return ")";
    }
    if (bootstrap_counted(tag)) {
        fprintf(generated, "necrosis_bootstrap_set(&%c%" PRId64 ", ", prefix, number);
        return ")";
    }
    fprintf(generated, "%c%" PRId64 " = ", prefix, number);
    return "";
}

static int64_t emit_value(int64_t field_index) {
    int64_t type = bootstrap_operand(field_index);
    if (type < 0) {
        fprintf(generated, "t%" PRId64, number);
        return bootstrap_slot_get(1, number);
    }
    if (type == BOOL) fputc(strcmp(field(field_index), "true") == 0 ? '1' : '0', generated);
    else if (type == INT) emit_integer((uint64_t)number);
    else if (type == CHAR || type == FLOAT) {
        uint64_t bits;
        const char *digits = field(field_index) + (type == CHAR ? 5 : 4);
        if (!hex_value(digits, type == CHAR ? 8 : 16, &bits)) return 0;
        emit_integer(bits);
    }
    return type;
}

static int64_t emit_operand_type(int64_t index) {
    int64_t type = bootstrap_operand(index);
    return type < 0 ? bootstrap_slot_get(1, number) : type;
}

/* A stored handle needs its own reference, which is the one its temporary
 * holds if this is the last use. An owner moves out of its slot. */
static int64_t emit_move_value(int64_t index, bool share) {
    if (share && last_reference(index)) {
        lifetimes[number].last_use = -1;
        return emit_value(index);
    }
    int64_t type = emit_operand_type(index);
    const char *wrapper = bootstrap_owned_payload(type) ? "necrosis_bootstrap_take(&"
                        : share && bootstrap_counted(type) ? "necrosis_bootstrap_share(" : NULL;
    if (wrapper) fputs(wrapper, generated);
    emit_value(index);
    if (wrapper) fputc(')', generated);
    return type;
}

/* Leaves the slot index in `number`. */
static int64_t owner_tag(int64_t index) {
    if (bootstrap_through(index)) return bootstrap_referent(bootstrap_slot_get(1, number));
    if (bootstrap_operand(index) < 0) return bootstrap_slot_get(1, number);
    return bootstrap_parse_int(index, -1) ? bootstrap_slot_get(0, number) : 0;
}

static int64_t emit_owner_place(int64_t index) {
    int64_t payload = bootstrap_owned_payload(owner_tag(index));
    if (!payload) return 0;
    const char *form = *field(index) == '*' ? "(*t%" PRId64 ")"
                     : *field(index) == '%' ? "t%" PRId64 : "l%" PRId64;
    fprintf(generated, form, number);
    return payload;
}

/* Tags stored beside payloads in the native runtime; see payload_tag in
 * crates/necrosis_codegen/src/abi.rs. */
static int payload_tag(int64_t tag) {
    switch (tag) {
        case INT: return 1;
        case BOOL: return 2;
        case STR: return 3;
        case RECORD: return 4;
        case OPTION: return 5;
        case RESULT: return 6;
        case MUT_INT_REF: return 7;
        case MUT_BOOL_REF: return 8;
        case MUT_STR_REF: return 9;
        case MUT_RECORD_REF: return 10;
        case FLOAT: return 11;
        case MUT_FLOAT_REF: return 12;
        case CHAR: return 13;
        case MUT_CHAR_REF: return 14;
        default: return tag >= REFERENCE_FLAG ? 15 : 0;
    }
}

static const char *tissue_word(int64_t tag) {
    if (vector_element(tag)) return "vector";
    if (map_kind(tag) || set_kind(tag)) return "map";
    if (queue_kind(tag)) return "queue";
    switch (tag) {
        case INT: return "int";
        case BOOL: return "bool";
        case FLOAT: return "float";
        case CHAR: return "char";
        case STR: return "str";
        case RECORD: return "record";
        case OPTION: return "option";
        case RESULT: return "result";
        default: return NULL;
    }
}

/* Runtime calls by MIR name. In a form, a digit is an argument and:
 *   @N  the argument as payload bits, with its own reference
 *   &N  the argument as payload bits, borrowed
 *   +N  the argument as a handle, with its own reference
 *   #N  the payload tag of the argument; #r of the result
 *   #k  the payload tag of a collection key; #v of its value or element
 *   ?   the tissue of the first argument
 *   %   its suffix in the assert_eq family
 *   $   the tissue of the payload of a new owner
 *   ^   the owner that receives an owned operation
 * A leading `!` marks payload bits as the result, and `=` a handle; both are
 * borrowed from an argument and need a reference of their own. */
static const char *const runtime_calls[][2] = {
    {"println", "print_?(0)"},
    {"eprintln", "eprint_str(0)"},
    {"print", "print(0)"},
    {"display", "display_?(0)"},
    {"assert_eq", "assert_eq%(0, 1)"},
    {"str_concat", "str_concat(0, 1)"},
    {"str_uppercase", "str_uppercase(0)"},
    {"str_len", "str_len(0)"},
    {"str_trim", "str_trim(0)"},
    {"str_slice", "str_slice(0, 1, 2)"},
    {"str_parse", "str_parse(0)"},
    {"str_split", "str_split(0, 1)"},
    {"str_byte_at", "str_byte_at(0, 1)"},
    {"format_join", "format_join(0)"},
    {"read_to_string", "read_to_string(0)"},
    {"read_line", "read_line()"},
    {"read_all", "read_all()"},
    {"args", "args()"},
    {"write", "write(0, 1)"},
    {"write_bytes", "write_bytes(0, 1)"},
    {"read_bytes", "read_bytes(0, 1)"},
    {"result_ok", "result_wrap(#0, @0)"},
    {"result_ok_str", "result_wrap(#0, @0)"},
    {"result_err", "result_err(+0)"},
    {"result_is_ok", "result_is_ok(0)"},
    {"result_int", "!result_payload(0, #r)"},
    {"result_str", "!result_payload(0, #r)"},
    {"result_payload", "!result_payload(0, #r)"},
    {"result_error", "=result_error(0)"},
    {"option_some", "option_wrap(#0, @0)"},
    {"option_none", "option_none()"},
    {"option_is_some", "option_is_some(0)"},
    {"option_int", "!option_payload(0, #r)"},
    {"option_payload", "!option_payload(0, #r)"},
    {"record_new", "record_new(0)"},
    {"record_set", "record_set(0, 1, #2, @2)"},
    {"record_get", "!record_get(0, 1, #r)"},
    {"vec_new", "vec_new(#v)"},
    {"vec_push", "vec_push_bits(0, @1)"},
    {"vec_get", "vec_get_tagged(0, 1, #v)"},
    {"vec_pop", "vec_pop_tagged(0, #v)"},
    {"vec_len", "vec_len(0)"},
    {"vec_index", "!vec_index_bits(0, 1)"},
    {"vec_set", "vec_set(0, 1, @2)"},
    {"len", "vec_len(0)"},
    {"index", "!vec_index_bits(0, 1)"},
    {"map_new", "map_new(#k, #v)"},
    {"map_insert", "map_insert(0, @1, @2)"},
    {"map_get", "map_get(0, &1, #v)"},
    {"map_len", "map_len(0)"},
    {"set_new", "map_new(#k, #v)"},
    {"set_insert", "set_insert(0, @1)"},
    {"set_contains", "set_contains(0, &1)"},
    {"set_len", "map_len(0)"},
    {"queue_new", "queue_new(#v)"},
    {"queue_push", "queue_push(0, @1)"},
    {"queue_pop", "queue_pop_tagged(0, #v)"},
    {"queue_peek", "queue_peek_tagged(0, #v)"},
    {"queue_len", "queue_len(0)"},
    {"own_str", "own_$(0)"},
    {"own_bits", "own_bits(0)"},
    {"own_aggregate", "own_$(0)"},
    {"own_vector", "own_$(0)"},
    {"own_collection", "own_$(0)"},
    /* Operations on an owned vector. */
    {"push", "owned_vector_push(^, @1)"},
    {"get", "vec_get_tagged(0, 1, #v)"},
    {"pop", "vec_pop_tagged(0, #v)"},
    {"set", "vec_set(0, 1, @2)"}
};

static bool emit_bits(int64_t index, bool share) {
    int64_t type = emit_operand_type(index);
    if (!payload_tag(type)) return false;
    if (!scalar_c(type)) fputs("(uintptr_t)", generated);
    return emit_move_value(index, share) == type;
}

/* The verifier has already checked operand tissues against the MIR name. */
static bool emit_runtime_form(const char *form, bool owned) {
    int64_t result = VOID;
    if (bootstrap_keyword(3) != UNDERSCORE && bootstrap_parse_int(3, -1)) {
        result = bootstrap_slot_get(1, number);
    }
    int64_t owner = bootstrap_owned_payload(result);
    int64_t receiver = owned ? bootstrap_owned_payload(owner_tag(4))
                     : field_count > 5 ? emit_operand_type(5) : owner ? owner : result;
    fputs("necrosis_rt_", generated);
    for (; *form; ++form) {
        bool share = *form == '@' || *form == '+';
        const char *word = NULL;
        switch (*form) {
            case '?': word = tissue_word(receiver); break;
            case '$': word = tissue_word(owner); break;
            case '%': word = receiver == STR ? "_str" : receiver == FLOAT ? "_float" : ""; break;
            case '^':
                if (!emit_owner_place(4)) return false;
                continue;
            case '#': {
                ++form;
                int64_t type = *form == 'r' ? result : *form == 'k' ? key_tissue(receiver)
                             : *form == 'v' ? value_tissue(receiver) : emit_operand_type(5 + *form - '0');
                if (!payload_tag(type)) return false;
                fprintf(generated, "%d", payload_tag(type));
                continue;
            }
            case '@':
            case '&':
                if (!emit_bits(5 + *++form - '0', share)) return false;
                continue;
            case '+':
                emit_move_value(5 + *++form - '0', share);
                continue;
            default:
                if (*form < '0' || *form > '9') {
                    fputc(*form, generated);
                } else if (*form == '0' && owned) {
                    fputs("necrosis_rt_owner_payload(", generated);
                    if (!emit_owner_place(4)) return false;
                    fputc(')', generated);
                } else if (emit_value(5 + *form - '0') <= 0) {
                    return false;
                }
                continue;
        }
        if (!word) return false;
        fputs(word, generated);
    }
    return true;
}

static bool emit_runtime_call(const char *name, bool owned) {
    if (strncmp(name, "typed_vec_", 10) == 0) name += 6;
    else if (strncmp(name, "str_vec_", 8) == 0) name += 4;
    const char *form = NULL;
    for (size_t i = 0; i < sizeof(runtime_calls) / sizeof(*runtime_calls); ++i) {
        if (strcmp(name, runtime_calls[i][0]) == 0) form = runtime_calls[i][1];
    }
    if (!form) return false;
    if (field_count == 5 && !owned && strncmp(name, "own_", 4) == 0) {
        if (!bootstrap_parse_int(3, -1)) return false;
        int64_t payload = bootstrap_owned_payload(bootstrap_slot_get(1, number));
        form = vector_element(payload) ? "new_owned_vector(#v)"
             : queue_kind(payload) ? "new_owned_queue(#v)" : "new_owned_map(#k, #v)";
    }
    if (bootstrap_keyword(3) == UNDERSCORE) return emit_runtime_form(form, owned);

    const char *end = emit_destination(1, 3);
    int64_t result = bootstrap_slot_get(1, number);
    bool bits = *form == '!', borrowed = bits || *form == '=';
    bool share = borrowed && bootstrap_counted(result);
    if (share) fputs("necrosis_bootstrap_share(", generated);
    if (bits && !scalar_c(result)) fprintf(generated, "(%s)(uintptr_t)", c_slot_type(result));
    if (!emit_runtime_form(form + borrowed, owned)) return false;
    if (share) fputc(')', generated);
    fputs(end, generated);
    return true;
}

static bool emit_call(void) {
    int64_t callee = bootstrap_rite_callee(4);
    if (callee < 0) return emit_runtime_call(field(4), false);
    const char *end = bootstrap_keyword(3) == UNDERSCORE ? "" : emit_destination(1, 3);
    fprintf(generated, "necrosis_bootstrap_rite_%" PRId64 "(", callee);
    for (size_t i = 5; i < field_count; ++i) {
        if (i != 5) fputs(", ", generated);
        if (emit_move_value((int64_t)i, false) <= 0) return false;
    }
    fprintf(generated, ")%s", end);
    return true;
}

static bool emit_binary_call(const char *function, const char *suffix) {
    fprintf(generated, "necrosis_rt_%s(", function);
    if (emit_value(4) <= 0) return false;
    fputs(", ", generated);
    if (emit_value(5) <= 0) return false;
    fprintf(generated, ")%s", suffix);
    return true;
}

static bool emit_binary(int64_t op) {
    static const struct { const char *word, *symbol; } operators[] = {
        {"add", " + "}, {"sub", " - "}, {"mul", " * "}, {"eq", " == "}, {"ne", " != "},
        {"lt", " < "}, {"le", " <= "}, {"gt", " > "}, {"ge", " >= "},
        {"and", " & "}, {"or", " | "}, {"xor", " ^ "}
    };
    const char *word = field(2);
    int64_t type = emit_operand_type(4);
    if (type == FLOAT) {
        fputs("necrosis_rt_float_", generated);
        fprintf(generated, "%s(", word);
        emit_value(4);
        fputs(", ", generated);
        emit_value(5);
        fputc(')', generated);
        return true;
    }
    if (type == STR && op == EQUALITY) {
        return emit_binary_call("str_equal", strcmp(word, "ne") == 0 ? " == 0" : "");
    }
    if (type == INT && strcmp(word, "div") == 0) return emit_binary_call("div_wrapping", "");
    if (type == INT && strcmp(word, "rem") == 0) return emit_binary_call("rem", "");
    if (op == BITWISE && word[0] == 's') {
        fprintf(generated, "necrosis_bootstrap_%s(", word);
        if (type != INT || emit_value(4) != INT) return false;
        fputs(", ", generated);
        if (emit_value(5) != INT) return false;
        fputc(')', generated);
        return true;
    }
    const char *symbol = NULL;
    for (size_t i = 0; i < sizeof(operators) / sizeof(*operators); ++i) {
        if (strcmp(word, operators[i].word) == 0) symbol = operators[i].symbol;
    }
    if (!symbol) return false;
    if (type == STR) {
        if (op != RELATIONAL || !emit_binary_call("str_compare", symbol)) return false;
        fputc('0', generated);
        return true;
    }
    if (!scalar_c(type)) return false;
    bool is_signed = type == INT && op == RELATIONAL;
    for (int64_t i = 4; i <= 5; ++i) {
        if (i == 5) fputs(symbol, generated);
        if (is_signed) fputs("necrosis_bootstrap_signed_value(", generated);
        if (emit_value(i) != type) return false;
        if (is_signed) fputc(')', generated);
    }
    return true;
}

/* A literal is an immortal object with the layout of an allocated string. */
static bool emit_string(void) {
    int64_t length = decode_string();
    if (length < 0) return false;
    fprintf(generated,
            "{\n    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[%" PRId64 "]; } text = {\n"
            "      {.count = IMMORTAL, .kind = KIND_STRING}, %" PRId64 ",\n      \"", length + 1, length);
    const unsigned char *bytes = (const unsigned char *)line + fields[4];
    for (int64_t i = 0; i < length; ++i) {
        if (i && i % 32 == 0) fputs("\"\n      \"", generated);
        fprintf(generated, "\\%03o", (unsigned)bytes[i]);
    }
    fputs("\"};\n    ", generated);
    const char *end = emit_destination(1, 3);
    fprintf(generated, "&text.length%s;\n  }\n", end);
    return !ferror(generated);
}

static bool emit_instruction(void) {
    int64_t op = bootstrap_keyword(2);
    fputs("  ", generated);
    if (op == STRING) return emit_string();
    if (op == STORE) {
        const char *end = emit_destination(0, 3);
        if (emit_move_value(4, true) <= 0) return false;
        fputs(end, generated);
    } else if (op == STORE_REF) {
        int64_t referent = bootstrap_referent(emit_operand_type(3));
        if (!referent) return false;
        const char *function = bootstrap_owned_payload(referent) ? "necrosis_bootstrap_replace("
                             : bootstrap_counted(referent) ? "necrosis_bootstrap_set(" : NULL;
        fputs(function ? function : "*", generated);
        emit_value(3);
        fputs(function ? ", " : " = ", generated);
        if (emit_move_value(4, true) != referent) return false;
        if (function) fputc(')', generated);
    } else if (op == RELEASE) {
        emit_index("necrosis_bootstrap_set(&l", 3);
        fputs(", NULL)", generated);
    } else if (op == DROP_OWNED) {
        fputs("necrosis_bootstrap_replace(&", generated);
        if (!emit_owner_place(3)) return false;
        fputs(", NULL)", generated);
    } else if (op == OWNED_VEC || op == OWNED_COLLECTION) {
        if (!emit_runtime_call(field(5), true)) return false;
    } else if (op == CALL) {
        if (!emit_call()) return false;
    } else if (op == TAKE_OWNED || op == READ_OWNED || op == LOAD || op == BORROW_LOCAL ||
               op == LOAD_REF || op == NEG || op == NOT || op == BINARY || op == EQUALITY ||
               op == RELATIONAL || op == BITWISE) {
        const char *end = emit_destination(1, 3);
        int64_t result = bootstrap_slot_get(1, number);
        if (op == TAKE_OWNED) {
            fputs("necrosis_bootstrap_take(&", generated);
            if (!emit_owner_place(4)) return false;
            fputc(')', generated);
        } else if (op == READ_OWNED) {
            const char *word = scalar_c(result) ? "bits" : tissue_word(result);
            if (!word) return false;
            fprintf(generated, "necrosis_rt_read_owned_%s(", word);
            if (emit_owner_place(4) != result) return false;
            fputc(')', generated);
        } else if (op == LOAD || op == LOAD_REF) {
            bool share = bootstrap_counted(result);
            if (share) fputs("necrosis_bootstrap_share(", generated);
            if (op == LOAD) {
                emit_index("l", 4);
            } else {
                fputc('*', generated);
                emit_value(4);
            }
            if (share) fputc(')', generated);
        } else if (op == BORROW_LOCAL) {
            emit_index("&l", 4);
        } else if (op == NEG || op == NOT) {
            fputs(op == NOT ? "!" : result == FLOAT ? "necrosis_rt_float_neg(" : "UINT64_C(0) - ", generated);
            if (emit_value(4) != result) return false;
            if (op == NEG && result == FLOAT) fputc(')', generated);
        } else if (!emit_binary(op)) {
            return false;
        }
        fputs(end, generated);
    } else {
        return false;
    }
    fputs(";\n", generated);
    return !ferror(generated);
}

int64_t bootstrap_emit_instruction(void) {
    if (!emit_instruction()) return 0;
    emit_finished_references();
    return !ferror(generated);
}

int64_t bootstrap_emit_terminator(int64_t op) {
    if (op == RETURN) {
        bool held = emit_counted + emit_owned != 0;
        if (field_count == 2) {
            fputs(held ? "  returned = " : "  return ", generated);
            int64_t type = emit_operand_type(1);
            bool moved = bootstrap_owned_payload(type) ||
                         (bootstrap_counted(type) && !last_reference(1));
            if (moved) fputs("necrosis_bootstrap_take(&", generated);
            if (emit_value(1) != emit_return_type) return 0;
            fputs(moved ? ");\n" : ";\n", generated);
        } else if (!held) {
            fputs("  return;\n", generated);
        }
        if (held) {
            fputs("  goto leave;\n", generated);
            emit_leaves = true;
        }
    } else if (op == PANIC) {
        fputs("  necrosis_rt_panic(", generated);
        if (emit_value(1) != STR) return 0;
        fputs(");\n", generated);
    } else if (op == JUMP) {
        emit_index("  goto b", 1);
        fputs(";\n", generated);
    } else if (op == BRANCH) {
        fputs("  if (", generated);
        if (emit_value(1) != BOOL) return 0;
        emit_index(") goto b", 2);
        emit_index("; else goto b", 3);
        fputs(";\n", generated);
    } else if (op == SWITCH) {
        fputs("  switch ((uint64_t)", generated);
        int64_t type = emit_value(1);
        if (type != INT && type != BOOL) return 0;
        fputs(") {\n", generated);
        for (size_t i = 3; i < field_count; i += 2) {
            if (!bootstrap_parse_int((int64_t)i, -1)) return 0;
            fputs("    case ", generated);
            emit_integer((uint64_t)number);
            emit_index(": goto b", (int64_t)(i + 1));
            fputs(";\n", generated);
        }
        emit_index("    default: goto b", 2);
        fputs(";\n  }\n", generated);
    } else {
        return 0;
    }
    return !ferror(generated);
}

void bootstrap_emit_end_rite(void) {
    if (emit_leaves) {
        fputs("leave: {\n  void *held[] = {\n", generated);
        emit_held_slots();
        fprintf(generated, "  };\n  necrosis_rt_clean_up(held, %zu, %zu);\n  }\n", emit_counted, emit_owned);
        if (emit_return_type != VOID) fputs("  return returned;\n", generated);
    }
    fputs("}\n", generated);
}

int64_t bootstrap_emit_finish(void) {
    if (entry_symbol < 0) return 0;
    fputs("int main(int argc, char **argv) {\n"
          "  necrosis_rt_set_args(argc, argv);\n", generated);
    fputs(entry_result == INT ? "  uint8_t status = (uint8_t)"
          : entry_result == RESULT ? "  void *result = " : "  ", generated);
    fprintf(generated, "necrosis_bootstrap_rite_%" PRId64 "();\n  necrosis_rt_check_owners();\n", entry_symbol);
    if (entry_result == RESULT) {
        fputs("  int status = necrosis_rt_result_status(result);\n"
              "  necrosis_rt_release(result);\n", generated);
    }
    fprintf(generated, "  necrosis_rt_check_live();\n  return %s;\n}\n", entry_result == VOID ? "0" : "status");
    if (fflush(generated) != 0 || fseeko(generated, 0, SEEK_SET) != 0) return 0;
    return copy_to_stdout(generated);
}

void bootstrap_close_input(void) {
    if (generated) fclose(generated);
    free(import_name);
    free(lifetimes);
    free(borrow_origins);
    free(borrow_rites);
    free(borrow_callers);
    if (spool) fclose(spool);
    free(line);
    free(fields);
    for (size_t i = 0; i < 2; ++i) free(slots[i]);
    free(signatures);
    free(signature_tags);
}

/* Reusable integer storage. Graph and dominance rules live in flow.nc. */
enum { FLOW_BUFFERS = 27 };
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
