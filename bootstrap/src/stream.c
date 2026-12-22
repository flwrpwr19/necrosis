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
static uint16_t *slots[2];
static size_t slot_capacity[2];
static size_t slot_count[2];

/* Seekable inputs are replayed in place. Pipes use an anonymous spool. */
static FILE *input;
static FILE *spool;
static off_t start;
static int64_t line_offset, next_offset;

FILE *bootstrap_lower_source(FILE *source);

static bool enabled(const char *name) {
    const char *value = getenv(name);
    return value && strcmp(value, "1") == 0;
}

int64_t bootstrap_prepare_input(void) {
    if (enabled("NECROSIS_BOOTSTRAP_SOURCE")) {
        input = spool = bootstrap_lower_source(stdin);
        return spool != NULL;
    }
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

int64_t bootstrap_emit_mir_requested(void) {
    return enabled("NECROSIS_BOOTSTRAP_EMIT_MIR");
}

static bool copy_to_stdout(FILE *source) {
    char buffer[8192];
    size_t count;
    while ((count = fread(buffer, 1, sizeof(buffer), source)) != 0) {
        if (fwrite(buffer, 1, count, stdout) != count) return false;
    }
    return !ferror(source) && fflush(stdout) == 0;
}

int64_t bootstrap_emit_verified_mir(void) {
    return bootstrap_replay_input() && copy_to_stdout(input);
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
    STORE_REF, UNDERSCORE, LOAD_REF, TAKE_OWNED, READ_OWNED, C_EXPORT, RELEASE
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
        {"owned_vec", OWNED_VEC}, {"owned_collection", OWNED_COLLECTION}, {"_", UNDERSCORE},
        {"release", RELEASE}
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
        case VECTOR_ELEMENT: return tag == vector_element(input);
        case MAP_KEY: return tag == (input == MAP ? STR : (input - TYPED_MAP) / TISSUE_STRIDE);
        case MAP_VALUE: return tag == (input == MAP ? INT : input % TISSUE_STRIDE);
        case SET_ELEMENT: return tag == (input == SET ? INT : input - TYPED_SET);
        case QUEUE_ELEMENT: return tag == (input == QUEUE ? INT : input - TYPED_QUEUE);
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


/* C11 bootstrap backend for checked scalars and mutable scalar references. Generated source is
 * staged until every rite has been lowered successfully. */
static FILE *generated;
static char *import_name;
static size_t import_capacity;
static bool import_name_valid;
static int64_t entry_symbol = -1, entry_result, emit_return_type;
static bool emit_has_owners;

int64_t bootstrap_emit_requested(void) {
    return enabled("NECROSIS_BOOTSTRAP_EMIT_C");
}

static bool scalar_c(int64_t tag) {
    return tag == INT || tag == BOOL || tag == FLOAT || tag == CHAR;
}

/* Preserve the bit representation of scalars and the pointer representation
 * of borrows across local slots, temporary slots, and rite signatures. */
static const char *c_slot_type(int64_t tag) {
    if (scalar_c(tag)) return "uint64_t";
    if (tag == STR) return "mir_string";
    if (tag == MUT_STR_REF) return "mir_string *";
    if (tag == RECORD || tag == LOCAL_RECORD) return "mir_record *";
    if (tag == MUT_RECORD_REF) return "mir_record **";
    if (tag == OPTION || tag == RESULT) return "mir_variant *";
    if (vector_element(tag)) return "mir_vector *";
    int64_t payload = bootstrap_owned_payload(tag);
    if (scalar_c(payload) || payload == STR || vector_element(payload) ||
        payload == RECORD || payload == OPTION || payload == RESULT) return "mir_owner *";
    int64_t referent = bootstrap_referent(tag);
    if (scalar_c(referent)) return "uint64_t *";
    if (vector_element(referent)) return "mir_vector **";
    if (vector_element(bootstrap_owned_payload(referent))) return "mir_owner **";
    return NULL;
}

static void emit_parameters(const uint16_t *types, uint32_t parameters, bool named) {
    if (parameters == 0) fputs("void", generated);
    for (uint32_t i = 0; i < parameters; ++i) {
        if (i) fputs(", ", generated);
        fputs(c_slot_type(types[i]), generated);
        if (named) fprintf(generated, " l%u", i);
    }
}

int64_t bootstrap_emit_begin(void) {
    for (size_t i = 0; i < signature_count; ++i) {
        const struct signature *sig = &signatures[i];
        uint16_t result = signature_tags[sig->offset];
        if (result != VOID && !c_slot_type(result)) return 0;
        for (uint32_t p = 0; p < sig->parameters; ++p) {
            if (!c_slot_type(signature_tags[(size_t)sig->offset + p + 1])) return 0;
        }
    }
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
        "               DBL_MANT_DIG == 53 && DBL_MAX_EXP == 1024, \"binary64 double required\");\n"
        "static inline double necrosis_bootstrap_float_value(uint64_t bits) {\n"
        "  double value;\n"
        "  memcpy(&value, &bits, sizeof(value));\n"
        "  return value;\n"
        "}\n"
        "static inline uint64_t necrosis_bootstrap_float_bits(double value) {\n"
        "  uint64_t bits;\n"
        "  memcpy(&bits, &value, sizeof(bits));\n"
        "  return bits;\n"
        "}\n"
        "static inline size_t necrosis_bootstrap_encode_char(uint64_t value, unsigned char bytes[4]) {\n"
        "  size_t length = value <= 0x7f ? 1 : value <= 0x7ff ? 2 : value <= 0xffff ? 3 : 4;\n"
        "  static const unsigned char lead[] = {0, 0, 0xc0, 0xe0, 0xf0};\n"
        "  for (size_t i = length - 1; i > 0; --i) {\n"
        "    bytes[i] = (unsigned char)(0x80 | (value & 0x3f));\n"
        "    value >>= 6;\n"
        "  }\n"
        "  bytes[0] = (unsigned char)(lead[length] | value);\n"
        "  return length;\n"
        "}\n"
        "static inline void necrosis_bootstrap_print_char(uint64_t value) {\n"
        "  unsigned char bytes[4];\n"
        "  size_t length = necrosis_bootstrap_encode_char(value, bytes);\n"
        "  fwrite(bytes, 1, length, stdout);\n"
        "  fputc('\\n', stdout);\n"
        "}\n"
        "typedef struct { const unsigned char *bytes; size_t length; } mir_string;\n"
        "static inline int necrosis_bootstrap_string_equal(mir_string a, mir_string b) {\n"
        "  return a.length == b.length && memcmp(a.bytes, b.bytes, a.length) == 0;\n"
        "}\n"
        "static inline int necrosis_bootstrap_string_compare(mir_string a, mir_string b) {\n"
        "  int order = memcmp(a.bytes, b.bytes, a.length < b.length ? a.length : b.length);\n"
        "  return order ? order : (a.length > b.length) - (a.length < b.length);\n"
        "}\n"
        "static inline void necrosis_bootstrap_print_string(FILE *stream, mir_string value) {\n"
        "  fwrite(value.bytes, 1, value.length, stream);\n"
        "  fputc('\\n', stream);\n"
        "}\n"
        "static inline _Noreturn void necrosis_bootstrap_string_panic(mir_string message) {\n"
        "  fputs(\"lesion: \", stderr);\n"
        "  necrosis_bootstrap_print_string(stderr, message);\n"
        "  exit(1);\n"
        "}\n"
        "static inline uint64_t necrosis_bootstrap_string_length(mir_string value) {\n"
        "  if (value.length > INT64_MAX) {\n"
        "    fputs(\"lesion: string length exceeds int range\\n\", stderr); exit(1);\n"
        "  }\n"
        "  return (uint64_t)value.length;\n"
        "}\n"
        "", generated);
    fputs(
        "typedef union mir_allocation mir_allocation;\n"
        "union mir_allocation {\n"
        "  mir_allocation *next;\n"
        "  max_align_t align;\n"
        "};\n"
        "static mir_allocation *necrosis_bootstrap_allocations;\n"
        "static inline void necrosis_bootstrap_free_allocations(void) {\n"
        "  while (necrosis_bootstrap_allocations) {\n"
        "    mir_allocation *next = necrosis_bootstrap_allocations->next;\n"
        "    free(necrosis_bootstrap_allocations);\n"
        "    necrosis_bootstrap_allocations = next;\n"
        "  }\n"
        "}\n"
        "static inline _Noreturn void necrosis_bootstrap_fail(const char *message) {\n"
        "  fputs(message, stderr);\n"
        "  exit(1);\n"
        "}\n"
        "static inline void *necrosis_bootstrap_allocate(size_t length) {\n"
        "  if (length > SIZE_MAX - sizeof(mir_allocation)) {\n"
        "    necrosis_bootstrap_fail(\"lesion: allocation is too large\\n\");\n"
        "  }\n"
        "  if (!necrosis_bootstrap_allocations && atexit(necrosis_bootstrap_free_allocations) != 0) {\n"
        "    necrosis_bootstrap_fail(\"lesion: could not register native allocation cleanup\\n\");\n"
        "  }\n"
        "  mir_allocation *item = malloc(sizeof(*item) + length);\n"
        "  if (!item) necrosis_bootstrap_fail(\"lesion: could not allocate native value\\n\");\n"
        "  item->next = necrosis_bootstrap_allocations;\n"
        "  necrosis_bootstrap_allocations = item;\n"
        "  return item + 1;\n"
        "}\n"
        "static inline mir_string necrosis_bootstrap_string_concat(mir_string a, mir_string b) {\n"
        "  if (a.length > SIZE_MAX - b.length) necrosis_bootstrap_fail(\"lesion: string is too large\\n\");\n"
        "  size_t length = a.length + b.length;\n"
        "  unsigned char *bytes = necrosis_bootstrap_allocate(length);\n"
        "  memcpy(bytes, a.bytes, a.length);\n"
        "  memcpy(bytes + a.length, b.bytes, b.length);\n"
        "  return (mir_string){bytes, length};\n"
        "}\n"
        "typedef struct mir_record mir_record;\n"
        "typedef struct mir_variant mir_variant;\n"
        "typedef struct mir_vector mir_vector;\n"
        "typedef union {\n"
        "  uint64_t bits;\n"
        "  mir_string string;\n"
        "  mir_record *record;\n"
        "  mir_variant *variant;\n"
        "  mir_vector *vector;\n"
        "  void *reference;\n"
        "} mir_payload;\n"
        "typedef struct { unsigned tag; mir_payload value; } mir_field;\n"
        "struct mir_record { size_t size; mir_field fields[]; };\n"
        "struct mir_variant { int error; mir_field payload; };\n"
        "static inline mir_record *necrosis_bootstrap_record_new(uint64_t count) {\n"
        "  if (count > (SIZE_MAX - sizeof(mir_record)) / sizeof(mir_field)) {\n"
        "    necrosis_bootstrap_fail(\"lesion: invalid record size\\n\");\n"
        "  }\n"
        "  size_t size = (size_t)count;\n"
        "  mir_record *record = necrosis_bootstrap_allocate(sizeof(*record) + size * sizeof(mir_field));\n"
        "  record->size = size;\n"
        "  for (size_t i = 0; i < size; ++i) record->fields[i].tag = 0;\n"
        "  return record;\n"
        "}\n"
        "static inline void necrosis_bootstrap_record_set(mir_record *record, uint64_t index,\n"
        "                                                unsigned tag, mir_payload value) {\n"
        "  if (index >= record->size) necrosis_bootstrap_fail(\"lesion: record field index is out of bounds\\n\");\n"
        "  if (record->fields[index].tag) necrosis_bootstrap_fail(\"lesion: record field is already initialized\\n\");\n"
        "  record->fields[index] = (mir_field){tag, value};\n"
        "}\n"
        "static inline mir_payload necrosis_bootstrap_record_get(mir_record *record, uint64_t index,\n"
        "                                                       unsigned tag) {\n"
        "  if (index >= record->size) necrosis_bootstrap_fail(\"lesion: record field index is out of bounds\\n\");\n"
        "  if (record->fields[index].tag != tag) {\n"
        "    necrosis_bootstrap_fail(\"lesion: record field tissue does not match\\n\");\n"
        "  }\n"
        "  return record->fields[index].value;\n"
        "}\n"
        "static inline mir_variant *necrosis_bootstrap_variant(int error, unsigned tag, mir_payload value) {\n"
        "  mir_variant *variant = necrosis_bootstrap_allocate(sizeof(*variant));\n"
        "  *variant = (mir_variant){error, {tag, value}};\n"
        "  return variant;\n"
        "}\n"
        "static inline mir_payload necrosis_bootstrap_payload(const mir_variant *variant, int error,\n"
        "                                                    unsigned tag, int option) {\n"
        "  if (!variant) necrosis_bootstrap_fail(\"lesion: accessed an absent Option payload\\n\");\n"
        "  if (variant->error != error || variant->payload.tag != tag) {\n"
        "    necrosis_bootstrap_fail(option ? \"lesion: invalid native Option payload\\n\" :\n"
        "                                    \"lesion: invalid native Result payload\\n\");\n"
        "  }\n"
        "  return variant->payload.value;\n"
        "}\n"
        "", generated);
    fputs(
        "struct mir_vector { size_t length, capacity; mir_payload *values; int owned; };\n"
        "static inline mir_vector *necrosis_bootstrap_vector_new(void) {\n"
        "  mir_vector *vector = necrosis_bootstrap_allocate(sizeof(*vector));\n"
        "  *vector = (mir_vector){0};\n"
        "  return vector;\n"
        "}\n"
        "static inline void necrosis_bootstrap_vector_push(mir_vector *vector, mir_payload value) {\n"
        "  if (vector->length == vector->capacity) {\n"
        "    if (vector->capacity > SIZE_MAX / sizeof(mir_payload) / 2) {\n"
        "      necrosis_bootstrap_fail(\"lesion: vector capacity overflow\\n\");\n"
        "    }\n"
        "    size_t capacity = vector->capacity ? vector->capacity * 2 : 4;\n"
        "    size_t bytes = capacity * sizeof(mir_payload);\n"
        "    mir_payload *values;\n"
        "    if (vector->owned) {\n"
        "      values = realloc(vector->values, bytes);\n"
        "      if (!values) necrosis_bootstrap_fail(\"lesion: could not grow owned vector\\n\");\n"
        "    } else {\n"
        "      values = necrosis_bootstrap_allocate(bytes);\n"
        "      if (vector->length) memcpy(values, vector->values, vector->length * sizeof(*values));\n"
        "    }\n"
        "    vector->values = values;\n"
        "    vector->capacity = capacity;\n"
        "  }\n"
        "  vector->values[vector->length++] = value;\n"
        "}\n"
        "static inline mir_payload necrosis_bootstrap_vector_index(mir_vector *vector, uint64_t index) {\n"
        "  if (index >= vector->length) necrosis_bootstrap_fail(\"lesion: index out of bounds\\n\");\n"
        "  return vector->values[index];\n"
        "}\n"
        "static inline void necrosis_bootstrap_vector_set(mir_vector *vector, uint64_t index, mir_payload value) {\n"
        "  if (index >= vector->length) necrosis_bootstrap_fail(\"lesion: index out of bounds\\n\");\n"
        "  vector->values[index] = value;\n"
        "}\n"
        "static inline mir_variant *necrosis_bootstrap_vector_get(mir_vector *vector, uint64_t index, unsigned tag) {\n"
        "  return index < vector->length ? necrosis_bootstrap_variant(0, tag, vector->values[index]) : NULL;\n"
        "}\n"
        "static inline mir_variant *necrosis_bootstrap_vector_pop(mir_vector *vector, unsigned tag) {\n"
        "  return vector->length ? necrosis_bootstrap_variant(0, tag, vector->values[--vector->length]) : NULL;\n"
        "}\n"
        "", generated);
    fputs(
        "enum mir_owner_kind { OWNER_VALUE, OWNER_VECTOR, OWNER_RECORD, OWNER_VARIANT };\n"
        "typedef struct { mir_payload value; enum mir_owner_kind kind; } mir_owner;\n"
        "static size_t necrosis_bootstrap_live_owners;\n"
        "static inline mir_owner *necrosis_bootstrap_owner(mir_payload value, enum mir_owner_kind kind) {\n"
        "  mir_owner *owner = malloc(sizeof(*owner));\n"
        "  if (!owner) necrosis_bootstrap_fail(\"lesion: could not allocate native owner\\n\");\n"
        "  *owner = (mir_owner){value, kind};\n"
        "  ++necrosis_bootstrap_live_owners;\n"
        "  return owner;\n"
        "}\n"
        "static inline mir_vector *necrosis_bootstrap_vector_copy(const mir_vector *source, int owned) {\n"
        "  mir_vector *copy = owned ? malloc(sizeof(*copy)) : necrosis_bootstrap_allocate(sizeof(*copy));\n"
        "  if (!copy) necrosis_bootstrap_fail(\"lesion: could not allocate owned vector\\n\");\n"
        "  *copy = (mir_vector){.owned = owned};\n"
        "  if (source && source->length) {\n"
        "    size_t bytes = source->length * sizeof(mir_payload);\n"
        "    copy->values = owned ? malloc(bytes) : necrosis_bootstrap_allocate(bytes);\n"
        "    if (!copy->values) necrosis_bootstrap_fail(\"lesion: could not allocate owned vector\\n\");\n"
        "    memcpy(copy->values, source->values, bytes);\n"
        "    copy->length = copy->capacity = source->length;\n"
        "  }\n"
        "  return copy;\n"
        "}\n"
        "static inline void *necrosis_bootstrap_copy(const void *source, size_t bytes, int owned) {\n"
        "  void *copy = owned ? malloc(bytes) : necrosis_bootstrap_allocate(bytes);\n"
        "  if (!copy) necrosis_bootstrap_fail(\"lesion: could not allocate owned aggregate\\n\");\n"
        "  memcpy(copy, source, bytes);\n"
        "  return copy;\n"
        "}\n"
        "static inline mir_record *necrosis_bootstrap_record_copy(mir_record *record, int owned) {\n"
        "  size_t bytes = sizeof(*record) + record->size * sizeof(mir_field);\n"
        "  return necrosis_bootstrap_copy(record, bytes, owned);\n"
        "}\n"
        "static inline mir_variant *necrosis_bootstrap_variant_copy(mir_variant *variant, int owned) {\n"
        "  return variant ? necrosis_bootstrap_copy(variant, sizeof(*variant), owned) : NULL;\n"
        "}\n"
        "static inline mir_owner *necrosis_bootstrap_take(mir_owner **slot) {\n"
        "  mir_owner *owner = *slot;\n"
        "  *slot = NULL;\n"
        "  return owner;\n"
        "}\n"
        "static inline void necrosis_bootstrap_drop(mir_owner **slot) {\n"
        "  mir_owner *owner = necrosis_bootstrap_take(slot);\n"
        "  if (!owner) return;\n"
        "  if (owner->kind == OWNER_VECTOR) {\n"
        "    free(owner->value.vector->values);\n"
        "    free(owner->value.vector);\n"
        "  }\n"
        "  if (owner->kind == OWNER_RECORD) free(owner->value.record);\n"
        "  if (owner->kind == OWNER_VARIANT) free(owner->value.variant);\n"
        "  free(owner);\n"
        "  --necrosis_bootstrap_live_owners;\n"
        "}\n"
        "static inline void necrosis_bootstrap_replace(mir_owner **slot, mir_owner *value) {\n"
        "  necrosis_bootstrap_drop(slot);\n"
        "  *slot = value;\n"
        "}\n"
        "static inline void necrosis_bootstrap_check_owners(void) {\n"
        "  if (necrosis_bootstrap_live_owners) necrosis_bootstrap_fail(\"lesion: native owners survived scope cleanup\\n\");\n"
        "}\n"
        "static inline int64_t necrosis_bootstrap_signed_value(uint64_t v) {\n"
        "  return v <= INT64_MAX ? (int64_t)v : -1 - (int64_t)(UINT64_MAX - v);\n"
        "}\n"
        "static inline uint64_t necrosis_bootstrap_divide(uint64_t a, uint64_t b, int rem) {\n"
        "  int64_t x = necrosis_bootstrap_signed_value(a), y = necrosis_bootstrap_signed_value(b);\n"
        "  if (!y) { fputs(\"division by zero\\n\", stderr); exit(1); }\n"
        "  if (x == INT64_MIN && y == -1) return rem ? 0 : a;\n"
        "  return (uint64_t)(rem ? x % y : x / y);\n"
        "}\n", generated);
    fputs(
        "static inline mir_string necrosis_bootstrap_text_copy(const unsigned char *bytes, size_t length) {\n"
        "  unsigned char *copy = necrosis_bootstrap_allocate(length);\n"
        "  memcpy(copy, bytes, length);\n"
        "  return (mir_string){copy, length};\n"
        "}\n"
        "static inline mir_string necrosis_bootstrap_display_int(uint64_t value) {\n"
        "  char bytes[32];\n"
        "  int length = snprintf(bytes, sizeof(bytes), \"%\" PRId64, necrosis_bootstrap_signed_value(value));\n"
        "  return necrosis_bootstrap_text_copy((const unsigned char *)bytes, (size_t)length);\n"
        "}\n"
        "static inline mir_string necrosis_bootstrap_display_float(uint64_t value) {\n"
        "  char bytes[32];\n"
        "  int length = snprintf(bytes, sizeof(bytes), \"%.17g\", necrosis_bootstrap_float_value(value));\n"
        "  return necrosis_bootstrap_text_copy((const unsigned char *)bytes, (size_t)length);\n"
        "}\n"
        "static inline mir_string necrosis_bootstrap_display_bool(uint64_t value) {\n"
        "  return value ? (mir_string){(const unsigned char *)\"true\", 4}\n"
        "               : (mir_string){(const unsigned char *)\"false\", 5};\n"
        "}\n"
        "static inline mir_string necrosis_bootstrap_display_char(uint64_t value) {\n"
        "  unsigned char bytes[4];\n"
        "  size_t length = necrosis_bootstrap_encode_char(value, bytes);\n"
        "  return necrosis_bootstrap_text_copy(bytes, length);\n"
        "}\n"
        "static inline mir_string necrosis_bootstrap_format_join(const mir_vector *pieces) {\n"
        "  size_t length = 0;\n"
        "  for (size_t i = 0; i < pieces->length; ++i) {\n"
        "    size_t bytes = pieces->values[i].string.length;\n"
        "    if (bytes > SIZE_MAX - length) necrosis_bootstrap_fail(\"lesion: formatted string exceeds native size\\n\");\n"
        "    length += bytes;\n"
        "  }\n"
        "  unsigned char *bytes = necrosis_bootstrap_allocate(length);\n"
        "  size_t offset = 0;\n"
        "  for (size_t i = 0; i < pieces->length; ++i) {\n"
        "    mir_string piece = pieces->values[i].string;\n"
        "    memcpy(bytes + offset, piece.bytes, piece.length);\n"
        "    offset += piece.length;\n"
        "  }\n"
        "  return (mir_string){bytes, length};\n"
        "}\n"
        "", generated);
    fputs(
        "static int necrosis_bootstrap_argument_count;\n"
        "static char **necrosis_bootstrap_argument_values;\n"
        "static inline int necrosis_bootstrap_utf8(const unsigned char *bytes, size_t length) {\n"
        "  for (size_t i = 0; i < length;) {\n"
        "    unsigned char lead = bytes[i++];\n"
        "    if (lead < 0x80) continue;\n"
        "    if (lead < 0xc2 || lead > 0xf4) return 0;\n"
        "    size_t trailing = lead < 0xe0 ? 1 : lead < 0xf0 ? 2 : 3;\n"
        "    if (length - i < trailing) return 0;\n"
        "    unsigned char first = bytes[i];\n"
        "    if ((lead == 0xe0 && first < 0xa0) || (lead == 0xed && first >= 0xa0) ||\n"
        "        (lead == 0xf0 && first < 0x90) || (lead == 0xf4 && first >= 0x90)) return 0;\n"
        "    while (trailing--) {\n"
        "      if ((bytes[i++] & 0xc0) != 0x80) return 0;\n"
        "    }\n"
        "  }\n"
        "  return 1;\n"
        "}\n"
        "static inline mir_vector *necrosis_bootstrap_args(void) {\n"
        "  mir_vector *arguments = necrosis_bootstrap_vector_new();\n"
        "  for (int i = 1; i < necrosis_bootstrap_argument_count; ++i) {\n"
        "    const unsigned char *bytes = (const unsigned char *)necrosis_bootstrap_argument_values[i];\n"
        "    size_t length = strlen(necrosis_bootstrap_argument_values[i]);\n"
        "    if (!necrosis_bootstrap_utf8(bytes, length)) {\n"
        "      necrosis_bootstrap_fail(\"lesion: command-line argument is not valid UTF-8\\n\");\n"
        "    }\n"
        "    necrosis_bootstrap_vector_push(arguments, (mir_payload){.string = {bytes, length}});\n"
        "  }\n"
        "  return arguments;\n"
        "}\n"
        "static inline mir_variant *necrosis_bootstrap_read_error(const char *message) {\n"
        "  mir_string text = necrosis_bootstrap_text_copy((const unsigned char *)message, strlen(message));\n"
        "  return necrosis_bootstrap_variant(1, 6, (mir_payload){.string = text});\n"
        "}\n"
        "static inline mir_variant *necrosis_bootstrap_read_all(void) {\n"
        "  unsigned char *bytes = NULL, chunk[4096];\n"
        "  size_t length = 0, capacity = 0, count;\n"
        "  while ((count = fread(chunk, 1, sizeof(chunk), stdin)) != 0) {\n"
        "    if (count > capacity - length) {\n"
        "      if (capacity > (SIZE_MAX - sizeof(chunk)) / 2) {\n"
        "        free(bytes);\n"
        "        return necrosis_bootstrap_read_error(strerror(EOVERFLOW));\n"
        "      }\n"
        "      capacity = capacity * 2 + sizeof(chunk);\n"
        "      unsigned char *expanded = realloc(bytes, capacity);\n"
        "      if (!expanded) {\n"
        "        free(bytes);\n"
        "        return necrosis_bootstrap_read_error(strerror(ENOMEM));\n"
        "      }\n"
        "      bytes = expanded;\n"
        "    }\n"
        "    memcpy(bytes + length, chunk, count);\n"
        "    length += count;\n"
        "  }\n"
        "  if (ferror(stdin)) {\n"
        "    int error = errno ? errno : EIO;\n"
        "    free(bytes);\n"
        "    return necrosis_bootstrap_read_error(strerror(error));\n"
        "  }\n"
        "  if (!necrosis_bootstrap_utf8(bytes, length)) {\n"
        "    free(bytes);\n"
        "    return necrosis_bootstrap_read_error(\"standard input is not valid UTF-8\");\n"
        "  }\n"
        "  mir_string text = necrosis_bootstrap_text_copy(bytes ? bytes : (const unsigned char *)\"\", length);\n"
        "  free(bytes);\n"
        "  return necrosis_bootstrap_variant(0, 6, (mir_payload){.string = text});\n"
        "}\n"
        "static inline mir_variant *necrosis_bootstrap_byte_at(mir_string value, uint64_t index) {\n"
        "  return index < value.length\n"
        "    ? necrosis_bootstrap_variant(0, 2, (mir_payload){.bits = value.bytes[index]}) : NULL;\n"
        "}\n"
        "", generated);
    for (size_t i = 0; i < signature_count; ++i) {
        const struct signature *sig = &signatures[i];
        fprintf(generated, "static %s necrosis_bootstrap_rite_%" PRId64 "(",
                signature_tags[sig->offset] == VOID ? "void" : c_slot_type(signature_tags[sig->offset]), sig->symbol);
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
        "atexit", "calloc", "exit", "fclose", "ferror", "fmod", "fprintf",
        "fopen", "fputc", "fputs", "fread", "free", "fwrite", "getchar", "getenv",
        "malloc", "memchr", "memcmp", "memcpy", "memmove", "memset", "printf",
        "putc", "putchar", "puts", "realloc", "snprintf", "stderr", "stdin",
        "stdout", "strerror", "strlen"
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

int64_t bootstrap_emit_rite(int64_t symbol, int64_t parameters, int64_t result, int64_t is_entry) {
    if (is_entry) {
        if (entry_symbol >= 0 || parameters != 0 ||
            (result != VOID && result != INT && result != RESULT)) return 0;
        entry_symbol = symbol;
        entry_result = result;
    }
    emit_return_type = result;
    emit_has_owners = false;
    for (size_t table = 0; table < 2; ++table) {
        for (size_t i = 0; i < slot_count[table]; ++i) {
            if (!c_slot_type(slots[table][i])) return 0;
            if (bootstrap_owned_payload(slots[table][i])) emit_has_owners = true;
        }
    }
    fprintf(generated, "static %s necrosis_bootstrap_rite_%" PRId64 "(", result == VOID ? "void" : c_slot_type(result), symbol);
    emit_parameters(slots[0], (uint32_t)parameters, true);
    fputs(") {\n", generated);
    for (size_t i = (size_t)parameters; i < slot_count[0]; ++i) {
        fprintf(generated, "  %s l%zu%s;\n", c_slot_type(slots[0][i]), i,
                bootstrap_owned_payload(slots[0][i]) ? " = NULL" : "");
    }
    for (size_t i = 0; i < slot_count[1]; ++i) {
        fprintf(generated, "  %s t%zu%s;\n", c_slot_type(slots[1][i]), i,
                bootstrap_owned_payload(slots[1][i]) ? " = NULL" : "");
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

static bool emit_destination(int64_t table, int64_t field_index) {
    if (!bootstrap_parse_int(field_index, -1)) abort();
    bool owned = bootstrap_owned_payload(bootstrap_slot_get(table, number)) != 0;
    if (owned) fputs("necrosis_bootstrap_replace(&", generated);
    fprintf(generated, "%c%" PRId64 "%s", table == 0 ? 'l' : 't', number, owned ? ", " : " = ");
    return owned;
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

static int64_t emit_move_value(int64_t index) {
    int64_t type = emit_operand_type(index);
    if (!bootstrap_owned_payload(type)) return emit_value(index);
    fputs("necrosis_bootstrap_take(&", generated);
    if (emit_value(index) != type) return 0;
    fputc(')', generated);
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

static const char *payload_member(int64_t type) {
    if (scalar_c(type)) return "bits";
    if (type == STR) return "string";
    if (type == RECORD) return "record";
    if (type == OPTION || type == RESULT) return "variant";
    if (bootstrap_referent(type) && c_slot_type(type)) return "reference";
    return NULL;
}

static bool emit_payload(int64_t index) {
    int64_t type = emit_operand_type(index);
    const char *member = payload_member(type);
    if (!member) return false;
    fprintf(generated, "%" PRId64 ", (mir_payload){.%s = ", type, member);
    if (emit_value(index) != type) return false;
    fputc('}', generated);
    return true;
}

enum aggregate_op {
    RECORD_NEW, RECORD_SET, RECORD_GET, OPTION_NONE, OPTION_SOME, OPTION_IS_SOME,
    RESULT_OK, RESULT_ERR, RESULT_IS_OK, OPTION_PAYLOAD, RESULT_PAYLOAD, RESULT_ERROR
};

static bool emit_aggregate_call(const char *name) {
    static const struct { const char *name; enum aggregate_op op; } intrinsics[] = {
        {"record_new", RECORD_NEW}, {"record_set", RECORD_SET}, {"record_get", RECORD_GET},
        {"option_none", OPTION_NONE}, {"option_some", OPTION_SOME}, {"option_is_some", OPTION_IS_SOME},
        {"result_ok", RESULT_OK}, {"result_ok_str", RESULT_OK}, {"result_err", RESULT_ERR},
        {"result_is_ok", RESULT_IS_OK}, {"option_int", OPTION_PAYLOAD}, {"option_payload", OPTION_PAYLOAD},
        {"result_int", RESULT_PAYLOAD}, {"result_str", RESULT_PAYLOAD}, {"result_payload", RESULT_PAYLOAD},
        {"result_error", RESULT_ERROR}
    };
    size_t index = 0;
    while (index < sizeof(intrinsics) / sizeof(*intrinsics) &&
           strcmp(name, intrinsics[index].name) != 0) ++index;
    if (index == sizeof(intrinsics) / sizeof(*intrinsics)) return false;

    enum aggregate_op op = intrinsics[index].op;
    int64_t result = VOID;
    if (op != RECORD_SET) {
        emit_index("t", 3);
        result = bootstrap_slot_get(1, number);
        fputs(" = ", generated);
    }
    switch (op) {
        case RECORD_NEW:
            fputs("necrosis_bootstrap_record_new(", generated);
            emit_value(5);
            fputc(')', generated);
            return true;
        case RECORD_SET:
        case RECORD_GET: {
            const char *member = op == RECORD_GET ? payload_member(result) : NULL;
            if (op == RECORD_GET && !member) return false;
            fputs(op == RECORD_SET ? "necrosis_bootstrap_record_set(" : "necrosis_bootstrap_record_get(", generated);
            emit_value(5);
            fputs(", ", generated);
            emit_value(6);
            fputs(", ", generated);
            if (op == RECORD_SET) {
                if (!emit_payload(7)) return false;
                fputc(')', generated);
            } else {
                fprintf(generated, "%" PRId64 ").%s", result, member);
            }
            return true;
        }
        case OPTION_NONE:
            fputs("NULL", generated);
            return true;
        case OPTION_IS_SOME:
            emit_value(5);
            fputs(" != NULL", generated);
            return true;
        case RESULT_IS_OK:
            fputc('!', generated);
            emit_value(5);
            fputs("->error", generated);
            return true;
        case OPTION_SOME:
        case RESULT_OK:
        case RESULT_ERR:
            fprintf(generated, "necrosis_bootstrap_variant(%d, ", op == RESULT_ERR);
            if (!emit_payload(5)) return false;
            fputc(')', generated);
            return true;
        case OPTION_PAYLOAD:
        case RESULT_PAYLOAD:
        case RESULT_ERROR: {
            const char *member = payload_member(result);
            if (!member) return false;
            fputs("necrosis_bootstrap_payload(", generated);
            emit_value(5);
            fprintf(generated, ", %d, %" PRId64 ", %d).%s", op == RESULT_ERROR, result,
                    op == OPTION_PAYLOAD, member);
            return true;
        }
    }
    return false;
}

/* The verifier has already checked the relation between the intrinsic
 * family, the receiver tissue, the element and the result. */
static void emit_vector_receiver(int64_t receiver, bool owned) {
    if (owned) {
        emit_owner_place(receiver);
        fputs("->value.vector", generated);
    } else {
        emit_value(receiver);
    }
}

static bool emit_vector_operation(const char *operation, int64_t element, int64_t receiver,
                                  int64_t argument, bool owned) {
    const char *member = payload_member(element);
    if (!member) return false;
    if (strcmp(operation, "push") == 0) {
        fputs("necrosis_bootstrap_vector_push(", generated);
        emit_vector_receiver(receiver, owned);
        fprintf(generated, ", (mir_payload){.%s = ", member);
        emit_value(argument);
        fputs("})", generated);
        return true;
    }
    if (strcmp(operation, "set") == 0) {
        fputs("necrosis_bootstrap_vector_set(", generated);
        emit_vector_receiver(receiver, owned);
        fputs(", ", generated);
        emit_value(argument);
        fprintf(generated, ", (mir_payload){.%s = ", member);
        emit_value(argument + 1);
        fputs("})", generated);
        return true;
    }
    emit_index("t", 3);
    fputs(" = ", generated);
    if (strcmp(operation, "len") == 0) {
        emit_vector_receiver(receiver, owned);
        fputs("->length", generated);
        return true;
    }
    if (strcmp(operation, "pop") == 0) {
        fputs("necrosis_bootstrap_vector_pop(", generated);
        emit_vector_receiver(receiver, owned);
        fprintf(generated, ", %" PRId64 ")", element);
        return true;
    }
    bool checked = strcmp(operation, "get") == 0;
    if (!checked && strcmp(operation, "index") != 0) return false;
    fputs(checked ? "necrosis_bootstrap_vector_get(" : "necrosis_bootstrap_vector_index(", generated);
    emit_vector_receiver(receiver, owned);
    fputs(", ", generated);
    emit_value(argument);
    if (checked) {
        fprintf(generated, ", %" PRId64 ")", element);
    } else {
        fprintf(generated, ").%s", member);
    }
    return true;
}

static bool emit_vector_call(const char *name) {
    const char *operation = name;
    if (strncmp(name, "typed_vec_", 10) == 0) operation += 10;
    else if (strncmp(name, "str_vec_", 8) == 0) operation += 8;
    else if (strncmp(name, "vec_", 4) == 0) operation += 4;
    else if (strcmp(name, "len") != 0 && strcmp(name, "index") != 0) return false;

    if (strcmp(operation, "new") == 0) {
        emit_index("t", 3);
        fputs(" = necrosis_bootstrap_vector_new()", generated);
        return true;
    }
    return emit_vector_operation(operation, vector_element(emit_operand_type(5)), 5, 6, false);
}

static const char *owner_copy_function(int64_t payload) {
    if (vector_element(payload)) return "necrosis_bootstrap_vector_copy";
    if (payload == RECORD) return "necrosis_bootstrap_record_copy";
    if (payload == OPTION || payload == RESULT) return "necrosis_bootstrap_variant_copy";
    return NULL;
}

static bool emit_owner_call(const char *name) {
    if (strcmp(name, "own_vector") != 0 && strcmp(name, "own_aggregate") != 0 &&
        strcmp(name, "own_bits") != 0 && strcmp(name, "own_str") != 0) return false;
    emit_destination(1, 3);
    int64_t payload = bootstrap_owned_payload(bootstrap_slot_get(1, number));
    const char *copy = owner_copy_function(payload);
    const char *member = vector_element(payload) ? "vector" : payload_member(payload);
    if (!member) return false;
    fprintf(generated, "necrosis_bootstrap_owner((mir_payload){.%s = ", member);
    if (copy) fprintf(generated, "%s(", copy);
    if (field_count == 5) fputs("NULL", generated);
    else if (emit_value(5) != payload) return false;
    if (copy) fputs(", 1)", generated);
    const char *kind = vector_element(payload) ? "OWNER_VECTOR" :
                       payload == RECORD ? "OWNER_RECORD" :
                       (payload == OPTION || payload == RESULT) ? "OWNER_VARIANT" : "OWNER_VALUE";
    fprintf(generated, "}, %s))", kind);
    return true;
}

static bool emit_call(void) {
    int64_t callee = bootstrap_rite_callee(4);
    bool output = bootstrap_keyword(3) != UNDERSCORE;
    if (callee >= 0) {
        bool owned = output && emit_destination(1, 3);
        fprintf(generated, "necrosis_bootstrap_rite_%" PRId64 "(", callee);
        for (size_t i = 5; i < field_count; ++i) {
            if (i != 5) fputs(", ", generated);
            if (!c_slot_type(emit_move_value((int64_t)i))) return false;
        }
        fputs(owned ? "))" : ")", generated);
        return true;
    }
    const char *name = field(4);
    if (output && strcmp(name, "display") == 0) {
        int64_t type = emit_operand_type(5);
        const char *wrapper = type == INT ? "necrosis_bootstrap_display_int" :
                              type == FLOAT ? "necrosis_bootstrap_display_float" :
                              type == BOOL ? "necrosis_bootstrap_display_bool" :
                              type == CHAR ? "necrosis_bootstrap_display_char" : NULL;
        if (!wrapper && type != STR) return false;
        emit_index("t", 3);
        fputs(" = ", generated);
        if (wrapper) fprintf(generated, "%s(", wrapper);
        emit_value(5);
        if (wrapper) fputc(')', generated);
        return true;
    }
    if (output && strcmp(name, "format_join") == 0) {
        emit_index("t", 3);
        fputs(" = necrosis_bootstrap_format_join(", generated);
        emit_value(5);
        fputc(')', generated);
        return true;
    }
    if (output && (strcmp(name, "str_len") == 0 || strcmp(name, "str_concat") == 0)) {
        bool concat = strcmp(name, "str_concat") == 0;
        emit_index("t", 3);
        fprintf(generated, " = %s(", concat ? "necrosis_bootstrap_string_concat" : "necrosis_bootstrap_string_length");
        if (emit_value(5) != STR) return false;
        if (concat) {
            fputs(", ", generated);
            if (emit_value(6) != STR) return false;
        }
        fputc(')', generated);
        return true;
    }
    if (output && (strcmp(name, "args") == 0 || strcmp(name, "read_all") == 0)) {
        emit_index("t", 3);
        fprintf(generated, " = necrosis_bootstrap_%s()", name);
        return true;
    }
    if (output && strcmp(name, "str_byte_at") == 0) {
        emit_index("t", 3);
        fputs(" = necrosis_bootstrap_byte_at(", generated);
        if (emit_value(5) != STR) return false;
        fputs(", ", generated);
        if (emit_value(6) != INT) return false;
        fputc(')', generated);
        return true;
    }
    if (!output && strcmp(name, "eprintln") == 0) {
        fputs("necrosis_bootstrap_print_string(stderr, ", generated);
        if (emit_value(5) != STR) return false;
        fputc(')', generated);
        return true;
    }
    if (strcmp(name, "println") != 0) return emit_aggregate_call(name) || emit_vector_call(name) || emit_owner_call(name);
    if (field_count != 6 || output) return false;
    int64_t type = emit_operand_type(5);
    if (type == BOOL) {
        fputs("puts(", generated);
        emit_value(5);
        fputs(" ? \"true\" : \"false\")", generated);
    } else if (type == INT) {
        fputs("printf(\"%\" PRId64 \"\\n\", necrosis_bootstrap_signed_value(", generated);
        emit_value(5);
        fputs("))", generated);
    } else if (type == FLOAT) {
        fputs("printf(\"%.17g\\n\", necrosis_bootstrap_float_value(", generated);
        emit_value(5);
        fputs("))", generated);
    } else if (type == STR) {
        fputs("necrosis_bootstrap_print_string(stdout, ", generated);
        emit_value(5);
        fputc(')', generated);
    } else if (type == CHAR) {
        fputs("necrosis_bootstrap_print_char(", generated);
        emit_value(5);
        fputc(')', generated);
    } else {
        return false;
    }
    return true;
}

static bool emit_wrapped_value(int64_t index, int64_t type, const char *wrapper) {
    if (wrapper) fprintf(generated, "%s(", wrapper);
    if (emit_value(index) != type) return false;
    if (wrapper) fputc(')', generated);
    return true;
}

static bool emit_binary(int64_t op) {
    static const struct { const char *word, *symbol; } operators[] = {
        {"add", "+"}, {"sub", "-"}, {"mul", "*"}, {"div", "/"},
        {"eq", "=="}, {"ne", "!="}, {"lt", "<"}, {"le", "<="}, {"gt", ">"}, {"ge", ">="}
    };
    const char *word = field(2);
    int64_t type = emit_operand_type(4);
    if (type == STR && op == EQUALITY) {
        if (strcmp(word, "ne") == 0) fputc('!', generated);
        fputs("necrosis_bootstrap_string_equal(", generated);
        if (emit_value(4) != STR) return false;
        fputs(", ", generated);
        if (emit_value(5) != STR) return false;
        fputc(')', generated);
        return true;
    }
    const char *symbol = NULL;
    for (size_t i = 0; i < sizeof(operators) / sizeof(*operators); ++i) {
        if (strcmp(word, operators[i].word) == 0) symbol = operators[i].symbol;
    }
    if (type == STR && op == RELATIONAL) {
        fputs("necrosis_bootstrap_string_compare(", generated);
        if (emit_value(4) != STR) return false;
        fputs(", ", generated);
        if (emit_value(5) != STR) return false;
        fprintf(generated, ") %s 0", symbol);
        return true;
    }
    if (!scalar_c(type)) return false;
    bool remainder = strcmp(word, "rem") == 0;
    if (type == INT && (remainder || strcmp(word, "div") == 0)) {
        fputs("necrosis_bootstrap_divide(", generated);
        if (emit_value(4) != INT) return false;
        fputs(", ", generated);
        if (emit_value(5) != INT) return false;
        fprintf(generated, ", %d)", remainder);
        return true;
    }
    const char *wrapper = type == FLOAT ? "necrosis_bootstrap_float_value" :
                          type == INT && op == RELATIONAL ? "necrosis_bootstrap_signed_value" : NULL;
    if (type == FLOAT && op == BINARY) fputs("necrosis_bootstrap_float_bits(", generated);
    if (remainder) {
        if (type != FLOAT) return false;
        fputs("fmod(", generated);
        if (!emit_wrapped_value(4, type, wrapper)) return false;
        fputs(", ", generated);
        if (!emit_wrapped_value(5, type, wrapper)) return false;
        fputc(')', generated);
    } else {
        if (!symbol || !emit_wrapped_value(4, type, wrapper)) return false;
        fprintf(generated, " %s ", symbol);
        if (!emit_wrapped_value(5, type, wrapper)) return false;
    }
    if (type == FLOAT && op == BINARY) fputc(')', generated);
    return true;
}

int64_t bootstrap_emit_instruction(void) {
    int64_t op = bootstrap_keyword(2);
    /* The arena keeps every counted value until the program exits. */
    if (op == RELEASE) return 1;
    fputs("  ", generated);
    if (op == STRING) {
        int64_t length = decode_string();
        if (length < 0) return 0;
        emit_index("t", 3);
        fputs(" = (mir_string){(const unsigned char *)\n    \"", generated);
        const unsigned char *bytes = (const unsigned char *)line + fields[4];
        for (int64_t i = 0; i < length; ++i) {
            if (i && i % 32 == 0) fputs("\"\n    \"", generated);
            fprintf(generated, "\\%03o", (unsigned)bytes[i]);
        }
        fprintf(generated, "\", %" PRId64 "}", length);
    } else if (op == STORE) {
        bool owned = emit_destination(0, 3);
        if (!c_slot_type(emit_move_value(4))) return 0;
        if (owned) fputc(')', generated);
    } else if (op == STORE_REF) {
        int64_t referent = bootstrap_referent(emit_operand_type(3));
        if (!c_slot_type(referent)) return 0;
        bool owned = bootstrap_owned_payload(referent) != 0;
        fputs(owned ? "necrosis_bootstrap_replace(" : "*", generated);
        emit_value(3);
        fputs(owned ? ", " : " = ", generated);
        if (emit_move_value(4) != referent) return 0;
        if (owned) fputc(')', generated);
    } else if (op == DROP_OWNED) {
        fputs("necrosis_bootstrap_drop(&", generated);
        if (!emit_owner_place(3)) return 0;
        fputc(')', generated);
    } else if (op == TAKE_OWNED) {
        emit_destination(1, 3);
        fputs("necrosis_bootstrap_take(&", generated);
        if (!emit_owner_place(4)) return 0;
        fputs("))", generated);
    } else if (op == READ_OWNED) {
        emit_index("t", 3);
        fputs(" = ", generated);
        int64_t result = bootstrap_slot_get(1, number);
        const char *copy = owner_copy_function(result);
        const char *member = vector_element(result) ? "vector" : payload_member(result);
        if (!member) return 0;
        if (copy) fprintf(generated, "%s(", copy);
        if (emit_owner_place(4) != result) return 0;
        fprintf(generated, "->value.%s", member);
        if (copy) fputs(", 0)", generated);
    } else if (op == OWNED_VEC) {
        int64_t element = vector_element(bootstrap_owned_payload(owner_tag(4)));
        if (!emit_vector_operation(field(5), element, 4, 6, true)) return 0;
    } else if (op == CALL) {
        if (!emit_call()) return 0;
    } else if (op == LOAD || op == BORROW_LOCAL || op == LOAD_REF || op == NEG ||
               op == NOT || op == BINARY || op == EQUALITY || op == RELATIONAL) {
        emit_index("t", 3);
        fputs(" = ", generated);
        if (op == LOAD) {
            emit_index("l", 4);
        } else if (op == BORROW_LOCAL) {
            emit_index("&l", 4);
        } else if (op == LOAD_REF) {
            fputc('*', generated);
            int64_t referent = bootstrap_referent(emit_value(4));
            if (!c_slot_type(referent)) return 0;
        } else if (op == NEG || op == NOT) {
            int64_t type = emit_operand_type(4);
            if (op == NEG && type == FLOAT) {
                if (emit_value(4) != FLOAT) return 0;
                fputs(" ^ (UINT64_C(1) << 63)", generated);
            } else {
                fputs(op == NEG ? "UINT64_C(0) - " : "!", generated);
                if (emit_value(4) != (op == NEG ? INT : BOOL)) return 0;
            }
        } else if (!emit_binary(op)) {
            return 0;
        }
    } else {
        return 0;
    }
    fputs(";\n", generated);
    return !ferror(generated);
}

static bool emit_return_with_owners(void) {
    fputs("  {\n", generated);
    if (emit_return_type != VOID) {
        fprintf(generated, "    %s returned = ", c_slot_type(emit_return_type));
        if (emit_move_value(1) != emit_return_type) return false;
        fputs(";\n", generated);
    }
    for (int table = 1; table >= 0; --table) {
        for (size_t i = slot_count[table]; i > 0; --i) {
            if (bootstrap_owned_payload(slots[table][i - 1])) {
                fprintf(generated, "    necrosis_bootstrap_drop(&%c%zu);\n", table ? 't' : 'l', i - 1);
            }
        }
    }
    fputs(emit_return_type == VOID ? "    return;\n" : "    return returned;\n", generated);
    fputs("  }\n", generated);
    return !ferror(generated);
}

int64_t bootstrap_emit_terminator(int64_t op) {
    if (op == RETURN) {
        if (emit_has_owners) return emit_return_with_owners();
        fputs("  return", generated);
        if (field_count == 2) {
            fputc(' ', generated);
            if (!c_slot_type(emit_move_value(1))) return 0;
        }
        fputs(";\n", generated);
    } else if (op == PANIC) {
        fputs("  necrosis_bootstrap_string_panic(", generated);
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
    fputs("}\n", generated);
}

int64_t bootstrap_emit_finish(void) {
    if (entry_symbol < 0) return 0;
    fputs("int main(int argc, char **argv) {\n"
          "  necrosis_bootstrap_argument_count = argc;\n"
          "  necrosis_bootstrap_argument_values = argv;\n", generated);
    if (entry_result == INT) {
        fprintf(generated, "  uint8_t status = (uint8_t)necrosis_bootstrap_rite_%" PRId64 "(); necrosis_bootstrap_check_owners(); return status;\n}\n", entry_symbol);
    } else if (entry_result == RESULT) {
        fprintf(generated, "  mir_variant *result = necrosis_bootstrap_rite_%" PRId64 "();\n", entry_symbol);
        fputs("  necrosis_bootstrap_check_owners();\n"
              "  if (result->error) necrosis_bootstrap_string_panic(result->payload.value.string);\n"
              "  return 0;\n}\n", generated);
    } else {
        fprintf(generated, "  necrosis_bootstrap_rite_%" PRId64 "(); necrosis_bootstrap_check_owners(); return 0;\n}\n", entry_symbol);
    }
    if (fflush(generated) != 0 || fseeko(generated, 0, SEEK_SET) != 0) return 0;
    return copy_to_stdout(generated);
}

void bootstrap_close_input(void) {
    if (generated) fclose(generated);
    free(import_name);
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
