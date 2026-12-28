#include <errno.h>
#include <float.h>
#include <inttypes.h>
#include <math.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef __APPLE__
#define NECROSIS_BOOTSTRAP_C_PREFIX "_"
#else
#define NECROSIS_BOOTSTRAP_C_PREFIX ""
#endif
#pragma STDC FP_CONTRACT OFF
_Static_assert(sizeof(double) == sizeof(uint64_t) && FLT_RADIX == 2 &&
               DBL_MANT_DIG == 53 && DBL_MAX_EXP == 1024, "binary64 double required");
#define allocate_in_region necrosis_private_allocate_in_region
#define argument_count necrosis_private_argument_count
#define argument_values necrosis_private_argument_values
#define block_alloc necrosis_private_block_alloc
#define block_class necrosis_private_block_class
#define block_free necrosis_private_block_free
#define block_free_class necrosis_private_block_free_class
#define buffer_alloc necrosis_private_buffer_alloc
#define buffer_free necrosis_private_buffer_free
#define buffer_grow necrosis_private_buffer_grow
#define checked_malloc necrosis_private_checked_malloc
#define chunk_next necrosis_private_chunk_next
#define chunk_remaining necrosis_private_chunk_remaining
#define copy_map necrosis_private_copy_map
#define copy_queue necrosis_private_copy_queue
#define copy_range necrosis_private_copy_range
#define counted_header necrosis_private_counted_header
#define drop_reference necrosis_private_drop_reference
#define encode_char necrosis_private_encode_char
#define file_error necrosis_private_file_error
#define find_byte necrosis_private_find_byte
#define find_uppercase necrosis_private_find_uppercase
#define float_from_bits necrosis_private_float_from_bits
#define float_to_bits necrosis_private_float_to_bits
#define free_blocks necrosis_private_free_blocks
#define hash_mix necrosis_private_hash_mix
#define is_boundary necrosis_private_is_boundary
#define is_counted necrosis_private_is_counted
#define is_space necrosis_private_is_space
#define live_object_count necrosis_private_live_object_count
#define live_objects necrosis_private_live_objects
#define map_entry necrosis_private_map_entry
#define map_grow necrosis_private_map_grow
#define map_key_equal necrosis_private_map_key_equal
#define map_lookup necrosis_private_map_lookup
#define map_mark necrosis_private_map_mark
#define map_rebuild necrosis_private_map_rebuild
#define map_start necrosis_private_map_start
#define map_store necrosis_private_map_store
#define new_owner necrosis_private_new_owner
#define next_scalar necrosis_private_next_scalar
#define none necrosis_private_none
#define none_object necrosis_private_none_object
#define object_alloc necrosis_private_object_alloc
#define object_kind necrosis_private_object_kind
#define open_path necrosis_private_open_path
#define option_copy necrosis_private_option_copy
#define option_kind necrosis_private_option_kind
#define option_read necrosis_private_option_read
#define overflow necrosis_private_overflow
#define own_copy necrosis_private_own_copy
#define owned_cleanup_registered necrosis_private_owned_cleanup_registered
#define owners necrosis_private_owners
#define push_in_region necrosis_private_push_in_region
#define queue_grow necrosis_private_queue_grow
#define queue_place necrosis_private_queue_place
#define read_owner_copy necrosis_private_read_owner_copy
#define read_stream necrosis_private_read_stream
#define read_text necrosis_private_read_text
#define record_field necrosis_private_record_field
#define release_buffers necrosis_private_release_buffers
#define release_children necrosis_private_release_children
#define release_inside necrosis_private_release_inside
#define release_owners necrosis_private_release_owners
#define release_payload necrosis_private_release_payload
#define release_pending necrosis_private_release_pending
#define release_region necrosis_private_release_region
#define retain_child necrosis_private_retain_child
#define retain_children necrosis_private_retain_children
#define retain_payload necrosis_private_retain_payload
#define some_int necrosis_private_some_int
#define string_alloc necrosis_private_string_alloc
#define string_copy necrosis_private_string_copy
#define text_hash necrosis_private_text_hash
#define uppercase_bytes necrosis_private_uppercase_bytes
#define uppercase_table necrosis_private_uppercase_table
#define valid_utf8 necrosis_private_valid_utf8
#define vector_grow necrosis_private_vector_grow
#define vector_has_index necrosis_private_vector_has_index
#define vector_index necrosis_private_vector_index
#define vector_push necrosis_private_vector_push
#define visit_children necrosis_private_visit_children
#define visit_payload necrosis_private_visit_payload
#define whitespace_table necrosis_private_whitespace_table
#define write_file necrosis_private_write_file
#define write_int necrosis_private_write_int
#include <errno.h>
#include <inttypes.h>
#include <math.h>
#include <stddef.h>
#include <string.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

_Noreturn void necrosis_rt_lesion_exit(const char *message) {
    fprintf(stderr, "%s\n", message);
    exit(1);
}

void necrosis_rt_print_int(int64_t value) {
    printf("%" PRId64 "\n", value);
}

void necrosis_rt_print_bool(int64_t value) {
    puts(value ? "true" : "false");
}

/* Native rite slots and aggregate payloads carry binary64 as integer bits.
 * memcpy keeps conversion defined without using type-punned pointers. */
static double float_from_bits(uint64_t bits) {
    double value;
    memcpy(&value, &bits, sizeof(value));
    return value;
}

static uint64_t float_to_bits(double value) {
    uint64_t bits;
    memcpy(&bits, &value, sizeof(bits));
    return bits;
}

#define FLOAT_BINARY(name, op) \
    uint64_t necrosis_rt_float_##name(uint64_t left, uint64_t right) { \
        return float_to_bits(float_from_bits(left) op float_from_bits(right)); \
    }
FLOAT_BINARY(add, +)
FLOAT_BINARY(sub, -)
FLOAT_BINARY(mul, *)
FLOAT_BINARY(div, /)
#undef FLOAT_BINARY

#define FLOAT_COMPARE(name, op) \
    int64_t necrosis_rt_float_##name(uint64_t left, uint64_t right) { \
        return float_from_bits(left) op float_from_bits(right); \
    }
FLOAT_COMPARE(eq, ==)
FLOAT_COMPARE(ne, !=)
FLOAT_COMPARE(lt, <)
FLOAT_COMPARE(le, <=)
FLOAT_COMPARE(gt, >)
FLOAT_COMPARE(ge, >=)
#undef FLOAT_COMPARE

uint64_t necrosis_rt_float_neg(uint64_t bits) {
    return bits ^ (UINT64_C(1) << 63);
}

uint64_t necrosis_rt_float_rem(uint64_t left, uint64_t right) {
    return float_to_bits(fmod(float_from_bits(left), float_from_bits(right)));
}

void necrosis_rt_print_float(uint64_t bits) {
    printf("%.17g\n", float_from_bits(bits));
}

void necrosis_rt_assert_eq_float(uint64_t actual, uint64_t expected) {
    if (float_from_bits(actual) != float_from_bits(expected)) {
        char message[128];
        snprintf(message, sizeof(message), "lesion: assert_eq failed (got %.17g, expected %.17g)",
                 float_from_bits(actual), float_from_bits(expected));
        necrosis_rt_lesion_exit(message);
    }
}

static size_t encode_char(uint64_t input, unsigned char bytes[4]) {
    // Verified native char values are Unicode scalars.
    uint32_t value = (uint32_t)input;
    if (value <= 0x7f) {
        bytes[0] = (unsigned char)value;
        return 1;
    }
    size_t length = value <= 0x7ff ? 2 : value <= 0xffff ? 3 : 4;
    for (size_t index = length - 1; index > 0; --index) {
        bytes[index] = (unsigned char)(0x80 | (value & 0x3f));
        value >>= 6;
    }
    static const unsigned char lead[] = {0, 0, 0xc0, 0xe0, 0xf0};
    bytes[0] = (unsigned char)(lead[length] | value);
    return length;
}

void necrosis_rt_print_char(uint64_t value) {
    unsigned char bytes[4];
    size_t length = encode_char(value, bytes);
    fwrite(bytes, 1, length, stdout);
    fputc('\n', stdout);
}

static _Noreturn void overflow(void) {
    necrosis_rt_lesion_exit("lesion E299: arithmetic overflow");
}

int64_t necrosis_rt_add(int64_t left, int64_t right) {
    int64_t result;
    if (__builtin_add_overflow(left, right, &result)) {
        overflow();
    }
    return result;
}

int64_t necrosis_rt_sub(int64_t left, int64_t right) {
    int64_t result;
    if (__builtin_sub_overflow(left, right, &result)) {
        overflow();
    }
    return result;
}

int64_t necrosis_rt_mul(int64_t left, int64_t right) {
    int64_t result;
    if (__builtin_mul_overflow(left, right, &result)) {
        overflow();
    }
    return result;
}

void necrosis_rt_assert_eq(int64_t actual, int64_t expected) {
    if (actual != expected) {
        char message[128];
        snprintf(message, sizeof(message),
                 "lesion: assert_eq failed (got %" PRId64 ", expected %" PRId64 ")",
                 actual, expected);
        necrosis_rt_lesion_exit(message);
    }
}

/* Each `~` owner allocates from its own region, released as a group. */
typedef struct AllocationPage AllocationPage;
struct AllocationPage {
    AllocationPage *previous;
    size_t used;
    size_t capacity;
    max_align_t alignment;
};

typedef struct {
    AllocationPage *pages;
    size_t minimum_page_size;
} Region;

static void release_region(Region *region) {
    while (region->pages) {
        AllocationPage *page = region->pages;
        region->pages = page->previous;
        free(page);
    }
}

static void *allocate_in_region(Region *region, size_t size) {
    size_t alignment = _Alignof(max_align_t);
    if (size > SIZE_MAX - (alignment - 1)) {
        necrosis_rt_lesion_exit("lesion: native allocation is too large");
    }
    size_t padded = (size + alignment - 1) / alignment * alignment;
    AllocationPage *page = region->pages;
    if (!page || padded > page->capacity - page->used) {
        size_t minimum = region->minimum_page_size;
        size_t capacity = padded > minimum ? padded : minimum;
        if (capacity > SIZE_MAX - sizeof(AllocationPage)) {
            necrosis_rt_lesion_exit("lesion: native allocation is too large");
        }
        page = malloc(sizeof(AllocationPage) + capacity);
        if (!page) {
            necrosis_rt_lesion_exit("lesion: native allocation failed");
        }
        page->previous = region->pages;
        page->used = 0;
        page->capacity = capacity;
        region->pages = page;
    }
    void *result = (unsigned char *)(page + 1) + page->used;
    page->used += padded;
    return result;
}

typedef enum {
    KIND_NONE,
    KIND_STRING,
    KIND_RECORD,
    KIND_OPTION,
    KIND_RESULT,
    KIND_VECTOR,
    KIND_MAP,
    KIND_QUEUE
} ObjectKind;

/* A 16-byte header sits immediately before every unowned handle. String
 * literals use the same layout in read-only data; see abi.rs. */
typedef struct ObjectHeader ObjectHeader;
struct ObjectHeader {
    uint32_t count;
    uint16_t kind;
    uint16_t size_class;
    ObjectHeader *next; /* Links objects waiting to be released. */
};

_Static_assert(sizeof(ObjectHeader) == 16, "generated literals depend on the header size");

/* An immortal count is never written. A count that overflows into this bit
 * leaks its object instead of releasing it early. */
#define IMMORTAL UINT32_C(0x80000000)

static void *checked_malloc(size_t size) {
    void *block = malloc(size);
    if (!block) {
        necrosis_rt_lesion_exit("lesion: native allocation failed");
    }
    return block;
}

/* The runtime in Necrosis has no texts, so it gives the number of one here. */
void necrosis_rt_memory_lesion(int64_t number) {
    static const char *const messages[] = {
        "lesion: native allocation failed",
        "lesion: native allocation is too large",
        "lesion: invalid record size",
        "lesion: record field index is out of bounds",
        "lesion: record field is already initialized",
        "lesion: record field tissue does not match",
        "lesion: accessed an absent Option payload",
        "lesion: invalid native Option payload",
        "lesion: invalid native Result payload",
        "lesion: index out of bounds",
        "lesion: vector is too large",
        "lesion: map is too large",
        "lesion: queue is too large",
    };
    necrosis_rt_lesion_exit(messages[number]);
}

#ifndef NECROSIS_OWN_MEMORY

#define BLOCK_UNIT ((size_t)16)
#define LARGEST_CLASS ((size_t)16)
#define CHUNK_SIZE ((size_t)65536)

typedef struct FreeBlock FreeBlock;
struct FreeBlock {
    FreeBlock *next;
};

static FreeBlock *free_blocks[LARGEST_CLASS + 1];
static unsigned char *chunk_next;
static size_t chunk_remaining;
static size_t live_objects;

/* Class zero uses malloc. The sanitizer build puts every block there so that
 * AddressSanitizer can see each release. */
static size_t block_class(size_t size) {
#ifdef NECROSIS_DEBUG_ALLOC
    (void)size;
    return 0;
#else
    return size <= LARGEST_CLASS * BLOCK_UNIT ? (size + BLOCK_UNIT - 1) / BLOCK_UNIT : 0;
#endif
}

static void *block_alloc(size_t size) {
    size_t class = block_class(size);
    if (!class) {
        return checked_malloc(size);
    }
    FreeBlock *block = free_blocks[class];
    if (block) {
        free_blocks[class] = block->next;
        return block;
    }
    size_t bytes = class * BLOCK_UNIT;
    if (chunk_remaining < bytes) {
        chunk_next = checked_malloc(CHUNK_SIZE);
        chunk_remaining = CHUNK_SIZE;
    }
    void *result = chunk_next;
    chunk_next += bytes;
    chunk_remaining -= bytes;
    return result;
}

static void block_free_class(void *pointer, size_t class) {
    if (!class) {
        free(pointer);
        return;
    }
    FreeBlock *block = pointer;
    block->next = free_blocks[class];
    free_blocks[class] = block;
}

static void block_free(void *pointer, size_t size) {
    if (pointer) {
        block_free_class(pointer, block_class(size));
    }
}

static void *object_alloc(size_t size, ObjectKind kind) {
    if (size > SIZE_MAX - sizeof(ObjectHeader)) {
        necrosis_rt_lesion_exit("lesion: native allocation is too large");
    }
    size_t bytes = sizeof(ObjectHeader) + size;
    ObjectHeader *header = block_alloc(bytes);
    *header = (ObjectHeader){
        .count = 1,
        .kind = (uint16_t)kind,
        .size_class = (uint16_t)block_class(bytes),
    };
    live_objects++;
    return header + 1;
}

#else

/* The runtime in Necrosis allocates, counts and releases. See runtime/src. */
int64_t necrosis_rt_block_take(int64_t size);
void necrosis_rt_block_give(int64_t address, int64_t size);
int64_t necrosis_rt_object_new(int64_t size, int64_t kind);
void necrosis_rt_retain(const void *handle);
void necrosis_rt_release(const void *handle);
void necrosis_rt_release_inside(int64_t value, int64_t kind);

/* Its own memory, and the places there that matter here. */
extern int64_t necrosis_state[26];
enum { STATE_LIVE_OBJECTS = 19, STATE_USE_MALLOC = 20 };

#ifdef NECROSIS_DEBUG_ALLOC
__attribute__((constructor)) static void use_malloc(void) {
    necrosis_state[STATE_USE_MALLOC] = 1;
}
#endif

static void *block_alloc(size_t size) {
    return (void *)(uintptr_t)necrosis_rt_block_take((int64_t)size);
}

static void block_free(void *pointer, size_t size) {
    necrosis_rt_block_give((int64_t)(uintptr_t)pointer, (int64_t)size);
}

static void *object_alloc(size_t size, ObjectKind kind) {
    return (void *)(uintptr_t)necrosis_rt_object_new((int64_t)size, kind);
}

#endif

/* A null region selects the reusable block allocator for unowned values. */
static void *buffer_alloc(Region *region, size_t size) {
    return region ? allocate_in_region(region, size) : block_alloc(size);
}

static void buffer_free(Region *region, void *buffer, size_t size) {
    if (!region) {
        block_free(buffer, size);
    }
}

/* A larger buffer with the bytes of the old one, which it replaces. */
static void *buffer_grow(Region *region, void *buffer, size_t size, size_t larger) {
#if !defined(NECROSIS_OWN_MEMORY) && !defined(NECROSIS_DEBUG_ALLOC)
    /* The C library can often extend a large block where it is. */
    if (!region && size && !block_class(size)) {
        void *moved = realloc(buffer, larger);
        if (!moved) {
            necrosis_rt_lesion_exit("lesion: native allocation failed");
        }
        return moved;
    }
#endif
    void *copy = buffer_alloc(region, larger);
    if (size) {
        memcpy(copy, buffer, size);
    }
    buffer_free(region, buffer, size);
    return copy;
}

static void retain_children(void *value, ObjectKind kind);

#ifndef NECROSIS_OWN_MEMORY

static ObjectHeader *counted_header(const void *handle) {
    if (!handle) {
        return NULL;
    }
    ObjectHeader *header = (ObjectHeader *)(uintptr_t)handle - 1;
    return header->count & IMMORTAL ? NULL : header;
}

void necrosis_rt_retain(const void *handle) {
    ObjectHeader *header = counted_header(handle);
    if (header) {
        header->count++;
    }
}

static void release_children(void *value, ObjectKind kind, ObjectHeader **pending);
static void release_buffers(void *value, ObjectKind kind);

static void drop_reference(const void *handle, ObjectHeader **pending) {
    ObjectHeader *header = counted_header(handle);
    if (header && --header->count == 0) {
        header->next = *pending;
        *pending = header;
    }
}

/* An explicit list keeps long chains from overflowing the native stack. */
static void release_pending(ObjectHeader *pending) {
    while (pending) {
        ObjectHeader *header = pending;
        pending = header->next;
        release_children(header + 1, header->kind, &pending);
        release_buffers(header + 1, header->kind);
        live_objects--;
        block_free_class(header, header->size_class);
    }
}

void necrosis_rt_release(const void *handle) {
    ObjectHeader *pending = NULL;
    drop_reference(handle, &pending);
    release_pending(pending);
}

static void release_inside(void *value, ObjectKind kind) {
    ObjectHeader *pending = NULL;
    release_children(value, kind, &pending);
    release_pending(pending);
}

static size_t live_object_count(void) {
    return live_objects;
}

#else

static void release_inside(void *value, ObjectKind kind) {
    necrosis_rt_release_inside((int64_t)(uintptr_t)value, kind);
}

static size_t live_object_count(void) {
    return (size_t)necrosis_state[STATE_LIVE_OBJECTS];
}

#endif

void necrosis_rt_check_live(void) {
    if (live_object_count() && getenv("NECROSIS_DEBUG_LEAKS")) {
        necrosis_rt_lesion_exit("lesion: native values survived program exit");
    }
}

typedef enum {
    PAYLOAD_INT = 1,
    PAYLOAD_STR = 3,
    PAYLOAD_RECORD = 4,
    PAYLOAD_OPTION = 5,
    PAYLOAD_RESULT = 6,
    RESULT_ERROR = -1 /* The payload is a string. */
} RuntimeTag;

/* Other tags are scalars or addresses of stack slots. */
static int is_counted(int64_t tag) {
    return tag == RESULT_ERROR || (tag >= PAYLOAD_STR && tag <= PAYLOAD_RESULT);
}

static void retain_payload(int64_t tag, uint64_t bits) {
    if (is_counted(tag)) {
        necrosis_rt_retain((const void *)(uintptr_t)bits);
    }
}

static void release_payload(int64_t tag, uint64_t bits) {
    if (is_counted(tag)) {
        necrosis_rt_release((const void *)(uintptr_t)bits);
    }
}

/* The kind of an object that is an option of itself, or the kind of an option. */
static ObjectKind option_kind(int64_t tag) {
    switch (tag) {
    case PAYLOAD_STR:
        return KIND_STRING;
    case PAYLOAD_RECORD:
        return KIND_RECORD;
    case PAYLOAD_RESULT:
        return KIND_RESULT;
    default:
        return KIND_OPTION;
    }
}

static ObjectKind object_kind(const void *handle) {
    return ((const ObjectHeader *)handle - 1)->kind;
}

typedef struct {
    size_t length;
    size_t capacity;
    uint64_t *values;
    int64_t tag;
} Vector;

void *necrosis_rt_vec_new(int64_t tag) {
    Vector *vector = object_alloc(sizeof(Vector), KIND_VECTOR);
    *vector = (Vector){.tag = tag};
    return vector;
}

/* Not inlined, so that the rest of a push is small enough to be. */
__attribute__((cold, noinline))
static void vector_grow(Region *region, Vector *vector) {
    if (vector->capacity > SIZE_MAX / sizeof(*vector->values) / 2) {
        necrosis_rt_lesion_exit("lesion: vector is too large");
    }
    size_t capacity = vector->capacity ? vector->capacity * 2 : 4;
    vector->values = buffer_grow(region, vector->values,
        vector->capacity * sizeof(*vector->values), capacity * sizeof(*vector->values));
    vector->capacity = capacity;
}

/* Takes over one reference to a counted value. */
static void push_in_region(Region *region, Vector *vector, uint64_t value) {
    if (vector->length == vector->capacity) {
        vector_grow(region, vector);
    }
    vector->values[vector->length++] = value;
}

static void vector_push(Vector *vector, uint64_t value) {
    push_in_region(NULL, vector, value);
}

void necrosis_rt_vec_push(void *handle, int64_t value) {
    vector_push(handle, (uint64_t)value);
}

void necrosis_rt_vec_push_bits(void *handle, uint64_t value) {
    vector_push(handle, value);
}

int64_t necrosis_rt_vec_len(const void *handle) {
    const Vector *vector = handle;
    return (int64_t)vector->length;
}

static int vector_has_index(const Vector *vector, int64_t index) {
    return index >= 0 && (uint64_t)index < vector->length;
}

static uint64_t vector_index(const Vector *vector, int64_t index) {
    if (!vector_has_index(vector, index)) {
        necrosis_rt_lesion_exit("lesion: index out of bounds");
    }
    return vector->values[index];
}

uint64_t necrosis_rt_vec_index_bits(const void *handle, int64_t index) {
    return vector_index(handle, index);
}

int64_t necrosis_rt_vec_index(const void *handle, int64_t index) {
    uint64_t bits = vector_index(handle, index);
    int64_t result;
    memcpy(&result, &bits, sizeof(result));
    return result;
}

void necrosis_rt_vec_set(void *handle, int64_t index, uint64_t value) {
    Vector *vector = handle;
    uint64_t previous = vector_index(vector, index);
    vector->values[index] = value;
    release_payload(vector->tag, previous);
}

/* For vectors whose elements are not counted. */
void necrosis_rt_vec_put(void *handle, int64_t index, uint64_t value) {
    Vector *vector = handle;
    if (!vector_has_index(vector, index)) {
        necrosis_rt_lesion_exit("lesion: index out of bounds");
    }
    vector->values[index] = value;
}

/* The program has checked the index. */
uint64_t necrosis_rt_vec_read(const void *handle, int64_t index) {
    const Vector *vector = handle;
    return vector->values[index];
}

void necrosis_rt_vec_write(void *handle, int64_t index, uint64_t value) {
    Vector *vector = handle;
    vector->values[index] = value;
}

int64_t necrosis_rt_div(int64_t left, int64_t right) {
    if (right == 0) {
        necrosis_rt_lesion_exit("lesion: division by zero");
    }
    if (left == INT64_MIN && right == -1) {
        overflow();
    }
    return left / right;
}

int64_t necrosis_rt_div_wrapping(int64_t left, int64_t right) {
    return left == INT64_MIN && right == -1 ? INT64_MIN : necrosis_rt_div(left, right);
}

int64_t necrosis_rt_rem(int64_t left, int64_t right) {
    if (right == 0) {
        necrosis_rt_lesion_exit("lesion: division by zero");
    }
    return right == -1 ? 0 : left % right;
}

typedef struct {
    uint64_t length;
    unsigned char bytes[];
} String;

int64_t necrosis_rt_str_equal(const void *left_handle, const void *right_handle) {
    const String *left = left_handle;
    const String *right = right_handle;
    size_t length = left->length;
    if (length != right->length) {
        return 0;
    }
    if (length > 64) {
        return memcmp(left->bytes, right->bytes, length) == 0;
    }
    /* Eight bytes at a time, counted from the object. The last eight end where the text
     * does, and can overlap those before them, or the length, which is the same. */
    const unsigned char *first = left_handle;
    const unsigned char *second = right_handle;
    uint64_t word, other;
    for (size_t at = sizeof(String); at < length; at += 8) {
        memcpy(&word, first + at, 8);
        memcpy(&other, second + at, 8);
        if (word != other) {
            return 0;
        }
    }
    memcpy(&word, first + length, 8);
    memcpy(&other, second + length, 8);
    return word == other;
}

/* UTF-8 bytes sort in the same order as the characters they encode. */
int64_t necrosis_rt_str_compare(const void *left_handle, const void *right_handle) {
    const String *left = left_handle;
    const String *right = right_handle;
    size_t shared = left->length < right->length ? left->length : right->length;
    int order = memcmp(left->bytes, right->bytes, shared);
    if (order) {
        return order < 0 ? -1 : 1;
    }
    return (left->length > right->length) - (left->length < right->length);
}

void necrosis_rt_assert_eq_str(const void *actual, const void *expected) {
    if (!necrosis_rt_str_equal(actual, expected)) {
        necrosis_rt_lesion_exit("lesion: assert_eq failed (strings differ)");
    }
}

void necrosis_rt_print_str(const void *handle) {
    const String *string = handle;
    fwrite(string->bytes, 1, string->length, stdout);
    fputc('\n', stdout);
}

void necrosis_rt_print(const void *handle) {
    const String *string = handle;
    fwrite(string->bytes, 1, string->length, stdout);
}

void necrosis_rt_eprint_str(const void *handle) {
    const String *string = handle;
    fwrite(string->bytes, 1, string->length, stderr);
    fputc('\n', stderr);
}

_Noreturn void necrosis_rt_panic(const void *handle) {
    const String *string = handle;
    fputs("lesion: ", stderr);
    necrosis_rt_eprint_str(string);
    exit(1);
}

static String *string_alloc(size_t length) {
    if (length > SIZE_MAX - sizeof(String) - 1) {
        necrosis_rt_lesion_exit("lesion: string is too large");
    }
    String *string = object_alloc(sizeof(String) + length + 1, KIND_STRING);
    string->length = length;
    string->bytes[length] = '\0';
    return string;
}

static const String *string_copy(const char *bytes) {
    size_t length = strlen(bytes);
    String *string = string_alloc(length);
    memcpy(string->bytes, bytes, length);
    return string;
}

typedef struct OwnerAllocation OwnerAllocation;
struct OwnerAllocation {
    OwnerAllocation *previous;
    OwnerAllocation *next;
    Region region;
    ObjectKind kind;
    void *value;
};

static OwnerAllocation *owners;
static int owned_cleanup_registered;

void necrosis_rt_drop_owned(OwnerAllocation *owner) {
    if (!owner) {
        return;
    }
    if (owner->previous) {
        owner->previous->next = owner->next;
    } else {
        owners = owner->next;
    }
    if (owner->next) {
        owner->next->previous = owner->previous;
    }
    release_inside(owner->value, owner->kind);
    release_region(&owner->region);
    free(owner);
}

/* Every return in a rite reaches one call to this. Counted slots come first in
 * the array, then `~` owners; empty slots are null. */
void necrosis_rt_clean_up(void **slots, int64_t counted, int64_t owned) {
    for (int64_t i = counted + owned; i > counted; i--) {
        necrosis_rt_drop_owned(slots[i - 1]);
    }
    for (int64_t i = 0; i < counted; i++) {
        necrosis_rt_release(slots[i]);
    }
}

static void release_owners(void) {
    while (owners) {
        necrosis_rt_drop_owned(owners);
    }
}

void necrosis_rt_check_owners(void) {
    if (owners && getenv("NECROSIS_DEBUG_LEAKS")) {
        necrosis_rt_lesion_exit("lesion: native owners survived scope cleanup");
    }
}

static OwnerAllocation *new_owner(size_t size, ObjectKind kind) {
    if (!owned_cleanup_registered) {
        if (atexit(release_owners) != 0) {
            necrosis_rt_lesion_exit("lesion: could not register native owner cleanup");
        }
        owned_cleanup_registered = 1;
    }
    OwnerAllocation *owner = checked_malloc(sizeof(OwnerAllocation));
    owner->previous = NULL;
    owner->next = owners;
    owner->region = (Region){.minimum_page_size = 256};
    owner->kind = kind;
    if (owners) {
        owners->previous = owner;
    }
    owners = owner;
    owner->value = allocate_in_region(&owner->region, size);
    return owner;
}

void *necrosis_rt_own_str(const String *source) {
    if (source->length > SIZE_MAX - sizeof(String) - 1) {
        necrosis_rt_lesion_exit("lesion: owned string is too large");
    }
    OwnerAllocation *owner = new_owner(sizeof(String) + source->length + 1, KIND_STRING);
    String *copy = owner->value;
    copy->length = source->length;
    memcpy(copy->bytes, source->bytes, source->length);
    copy->bytes[source->length] = 0;
    return owner;
}

void *necrosis_rt_read_owned_str(const OwnerAllocation *owner) {
    const String *value = owner->value;
    String *copy = string_alloc(value->length);
    memcpy(copy->bytes, value->bytes, value->length);
    return copy;
}

void *necrosis_rt_own_vector(const Vector *source) {
    OwnerAllocation *owner = new_owner(sizeof(Vector), KIND_VECTOR);
    Vector *copy = owner->value;
    *copy = (Vector){
        .length = source->length,
        .capacity = source->length,
        .tag = source->tag,
    };
    if (source->length) {
        size_t bytes = source->length * sizeof(*source->values);
        copy->values = allocate_in_region(&owner->region, bytes);
        memcpy(copy->values, source->values, bytes);
        retain_children(copy, KIND_VECTOR);
    }
    return owner;
}

void *necrosis_rt_new_owned_vector(int64_t tag) {
    OwnerAllocation *owner = new_owner(sizeof(Vector), KIND_VECTOR);
    *(Vector *)owner->value = (Vector){.tag = tag};
    return owner;
}

void *necrosis_rt_read_owned_vector(const OwnerAllocation *owner) {
    const Vector *source = owner->value;
    Vector *copy = necrosis_rt_vec_new(source->tag);
    if (source->length) {
        size_t bytes = source->length * sizeof(*source->values);
        copy->values = block_alloc(bytes);
        memcpy(copy->values, source->values, bytes);
        copy->length = source->length;
        copy->capacity = source->length;
        retain_children(copy, KIND_VECTOR);
    }
    return copy;
}

void *necrosis_rt_owner_payload(OwnerAllocation *owner) {
    return owner->value;
}

void necrosis_rt_owned_vector_push(OwnerAllocation *owner, uint64_t value) {
    push_in_region(&owner->region, owner->value, value);
}

static void *own_copy(const void *value, size_t size, ObjectKind kind) {
    OwnerAllocation *owner = new_owner(size, kind);
    memcpy(owner->value, value, size);
    retain_children(owner->value, kind);
    return owner;
}

static void *read_owner_copy(const OwnerAllocation *owner, size_t size) {
    void *value = object_alloc(size, owner->kind);
    memcpy(value, owner->value, size);
    retain_children(value, owner->kind);
    return value;
}

void *necrosis_rt_own_bits(uint64_t bits) {
    return own_copy(&bits, sizeof(bits), KIND_NONE);
}

uint64_t necrosis_rt_read_owned_bits(const OwnerAllocation *owner) {
    uint64_t bits;
    memcpy(&bits, owner->value, sizeof(bits));
    return bits;
}

void *necrosis_rt_str_concat(const void *left_handle, const void *right_handle) {
    const String *left = left_handle;
    const String *right = right_handle;
    if (left->length > SIZE_MAX - right->length) {
        necrosis_rt_lesion_exit("lesion: string is too large");
    }
    String *joined = string_alloc(left->length + right->length);
    memcpy(joined->bytes, left->bytes, left->length);
    memcpy(joined->bytes + left->length, right->bytes, right->length);
    return joined;
}

typedef struct {
    int64_t tag;
    uint64_t bits;
} Result;

void *necrosis_rt_own_result(const Result *source) {
    return own_copy(source, sizeof(*source), KIND_RESULT);
}

void *necrosis_rt_read_owned_result(const OwnerAllocation *owner) {
    return read_owner_copy(owner, sizeof(Result));
}

/* Takes over one reference to a counted payload. */
void *necrosis_rt_result_wrap(int64_t tag, uint64_t bits) {
    Result *result = object_alloc(sizeof(Result), KIND_RESULT);
    *result = (Result){.tag = tag, .bits = bits};
    return result;
}

void *necrosis_rt_result_ok(int64_t value) {
    return necrosis_rt_result_wrap(PAYLOAD_INT, (uint64_t)value);
}

void *necrosis_rt_result_ok_str(const void *value) {
    return necrosis_rt_result_wrap(PAYLOAD_STR, (uintptr_t)value);
}

void *necrosis_rt_result_err(const void *error) {
    return necrosis_rt_result_wrap(RESULT_ERROR, (uintptr_t)error);
}

int64_t necrosis_rt_result_is_ok(const void *handle) {
    const Result *result = handle;
    return result->tag != RESULT_ERROR;
}

uint64_t necrosis_rt_result_payload(const void *handle, int64_t tag) {
    const Result *result = handle;
    if (result->tag != tag) {
        necrosis_rt_lesion_exit("lesion: invalid native Result payload");
    }
    return result->bits;
}

int64_t necrosis_rt_result_int(const void *handle) {
    return (int64_t)necrosis_rt_result_payload(handle, PAYLOAD_INT);
}

const void *necrosis_rt_result_str(const void *handle) {
    return (const void *)(uintptr_t)necrosis_rt_result_payload(handle, PAYLOAD_STR);
}

const void *necrosis_rt_result_error(const void *handle) {
    return (const void *)(uintptr_t)necrosis_rt_result_payload(handle, RESULT_ERROR);
}

int necrosis_rt_result_status(const void *handle) {
    const Result *result = handle;
    if (result->tag == RESULT_ERROR) {
        necrosis_rt_panic((const void *)(uintptr_t)result->bits);
    }
    return 0;
}

static void *file_error(int error) {
    return necrosis_rt_result_err(string_copy(error ? strerror(error) : "file operation failed"));
}

static FILE *open_path(const String *path, const char *mode) {
    if (memchr(path->bytes, '\0', path->length)) {
        errno = EINVAL;
        return NULL;
    }
    return fopen((const char *)path->bytes, mode);
}

static int valid_utf8(const unsigned char *data, size_t length) {
    size_t i = 0;
    while (i < length) {
        unsigned char byte = data[i++];
        if (byte < 0x80) {
            continue;
        }
        if (byte < 0xC2 || byte > 0xF4) {
            return 0;
        }
        size_t tails = byte < 0xE0 ? 1 : byte < 0xF0 ? 2 : 3;
        if (length - i < tails) {
            return 0;
        }
        unsigned char next = data[i];
        if ((byte == 0xE0 && next < 0xA0) || (byte == 0xED && next >= 0xA0)
            || (byte == 0xF0 && next < 0x90) || (byte == 0xF4 && next >= 0x90)) {
            return 0;
        }
        for (size_t j = 0; j < tails; ++j) {
            if ((data[i++] & 0xC0) != 0x80) {
                return 0;
            }
        }
    }
    return 1;
}

/* Reads the rest of a stream, without closing it. The result is zero or the error;
 * the caller frees the bytes in both cases. */
static int read_stream(FILE *file, unsigned char **bytes, size_t *length) {
    size_t capacity = 0;
    unsigned char chunk[4096];
    *bytes = NULL;
    *length = 0;
    for (;;) {
        errno = 0;
        size_t count = fread(chunk, 1, sizeof(chunk), file);
        if (count > SIZE_MAX - *length) {
            return EOVERFLOW;
        }
        if (*length + count > capacity) {
            capacity = capacity < SIZE_MAX / 2 && capacity * 2 >= *length + count
                ? capacity * 2 : *length + count;
            unsigned char *expanded = realloc(*bytes, capacity);
            if (!expanded) {
                return ENOMEM;
            }
            *bytes = expanded;
        }
        if (count) {
            memcpy(*bytes + *length, chunk, count);
            *length += count;
        }
        if (count != sizeof(chunk)) {
            if (!ferror(file)) {
                return 0;
            }
            if (errno != EINTR) {
                return errno ? errno : EIO;
            }
            clearerr(file);
        }
    }
}

/* Reads the rest of a stream into a Result, without closing it. */
static void *read_text(FILE *file, const char *invalid) {
    unsigned char *bytes;
    size_t length;
    int error = read_stream(file, &bytes, &length);
    if (error || !valid_utf8(bytes, length)) {
        free(bytes);
        return error ? file_error(error) : necrosis_rt_result_err(string_copy(invalid));
    }
    String *string = string_alloc(length);
    if (length) {
        memcpy(string->bytes, bytes, length);
    }
    free(bytes);
    return necrosis_rt_result_ok_str(string);
}

void *necrosis_rt_read_to_string(const void *path) {
    FILE *file = open_path(path, "rb");
    if (!file) {
        return file_error(errno);
    }
    void *result = read_text(file, "file is not valid UTF-8");
    fclose(file);
    return result;
}

void *necrosis_rt_read_all(void) {
    return read_text(stdin, "standard input is not valid UTF-8");
}

static void *write_file(const String *path, const void *bytes, size_t length) {
    FILE *file = open_path(path, "wb");
    if (!file) {
        return file_error(errno);
    }
    int error = 0;
    if (length && fwrite(bytes, 1, length, file) != length) {
        error = errno ? errno : EIO;
    }
    if (fclose(file) != 0 && !error) {
        error = errno ? errno : EIO;
    }
    return error ? file_error(error) : necrosis_rt_result_ok(0);
}

void *necrosis_rt_write(const void *path, const void *contents_handle) {
    const String *contents = contents_handle;
    return write_file(path, contents->bytes, contents->length);
}

/* Appends one integer for each byte of the file, or leaves the vector as it was. */
void *necrosis_rt_read_bytes(const void *path, void *vector_handle) {
    FILE *file = open_path(path, "rb");
    if (!file) {
        return file_error(errno);
    }
    unsigned char *bytes;
    size_t length;
    int error = read_stream(file, &bytes, &length);
    fclose(file);
    if (error) {
        free(bytes);
        return file_error(error);
    }
    Vector *vector = vector_handle;
    if (length > SIZE_MAX / sizeof(*vector->values) - vector->length) {
        necrosis_rt_lesion_exit("lesion: vector is too large");
    }
    size_t total = vector->length + length;
    if (total > vector->capacity) {
        vector->values = buffer_grow(NULL, vector->values,
            vector->capacity * sizeof(*vector->values), total * sizeof(*vector->values));
        vector->capacity = total;
    }
    for (size_t index = 0; index < length; ++index) {
        vector->values[vector->length++] = bytes[index];
    }
    free(bytes);
    return necrosis_rt_result_ok(0);
}

/* Each integer is one byte, checked before the file changes. */
void *necrosis_rt_write_bytes(const void *path, const void *values_handle) {
    const Vector *values = values_handle;
    unsigned char *bytes = checked_malloc(values->length + 1);
    for (size_t index = 0; index < values->length; ++index) {
        if (values->values[index] > UINT8_MAX) {
            char message[64];
            snprintf(message, sizeof(message), "byte %" PRId64 " is outside 0 to 255",
                     (int64_t)values->values[index]);
            free(bytes);
            return necrosis_rt_result_err(string_copy(message));
        }
        bytes[index] = (unsigned char)values->values[index];
    }
    void *result = write_file(path, bytes, values->length);
    free(bytes);
    return result;
}

/* Included after the object allocator, Vector, and String definitions.
 * Insertions take over one reference to each counted key and value.
 *
 * An option of a text, a record or a result is that value itself, without an object of its
 * own: the kind in the header tells them apart. `Option` is the object for the others. */

typedef struct {
    int64_t tag;
    uint64_t bits;
} Option;

static const struct {
    ObjectHeader header;
    Option value;
} none_object = {.header = {.count = IMMORTAL, .kind = KIND_OPTION}};
static const Option *const none = &none_object.value;

/* What an option holds, also if it has no object of its own. */
static Option option_read(const void *handle) {
    int64_t tag;
    switch (object_kind(handle)) {
    case KIND_OPTION:
        return *(const Option *)handle;
    case KIND_STRING:
        tag = PAYLOAD_STR;
        break;
    case KIND_RECORD:
        tag = PAYLOAD_RECORD;
        break;
    default:
        tag = PAYLOAD_RESULT;
    }
    return (Option){.tag = tag, .bits = (uintptr_t)handle};
}

/* An owned option always has its object, so that its region can hold it. */
void *necrosis_rt_own_option(const void *source) {
    Option option = option_read(source);
    return own_copy(&option, sizeof(option), KIND_OPTION);
}

void *necrosis_rt_read_owned_option(const OwnerAllocation *owner) {
    return read_owner_copy(owner, sizeof(Option));
}

/* Takes over one reference to a counted payload. */
const void *necrosis_rt_option_wrap(int64_t tag, uint64_t bits) {
    if (option_kind(tag) != KIND_OPTION) {
        return (const void *)(uintptr_t)bits;
    }
    Option *option = object_alloc(sizeof(Option), KIND_OPTION);
    *option = (Option){.tag = tag, .bits = bits};
    return option;
}

static const void *option_copy(int64_t tag, uint64_t bits) {
    retain_payload(tag, bits);
    return necrosis_rt_option_wrap(tag, bits);
}

static const void *some_int(int64_t value) {
    return necrosis_rt_option_wrap(PAYLOAD_INT, (uint64_t)value);
}

const void *necrosis_rt_option_none(void) {
    return none;
}

const void *necrosis_rt_vec_get_tagged(const void *handle, int64_t index, int64_t tag) {
    const Vector *vector = handle;
    return vector_has_index(vector, index)
        ? option_copy(tag, vector->values[index]) : none;
}

const void *necrosis_rt_vec_pop_tagged(void *handle, int64_t tag) {
    Vector *vector = handle;
    if (!vector->length) {
        return none;
    }
    return necrosis_rt_option_wrap(tag, vector->values[--vector->length]);
}

const void *necrosis_rt_vec_get(const void *handle, int64_t index) {
    return necrosis_rt_vec_get_tagged(handle, index, PAYLOAD_INT);
}

const void *necrosis_rt_vec_pop(void *handle) {
    return necrosis_rt_vec_pop_tagged(handle, PAYLOAD_INT);
}

/* The functions that end in find, take or first give an option of a number
   without an object: they return whether there is one and put it in `bits`. */
int64_t necrosis_rt_vec_find(const void *handle, int64_t index, uint64_t *bits) {
    const Vector *vector = handle;
    if (!vector_has_index(vector, index)) {
        return 0;
    }
    *bits = vector->values[index];
    return 1;
}

int64_t necrosis_rt_vec_take(void *handle, uint64_t *bits) {
    Vector *vector = handle;
    if (!vector->length) {
        return 0;
    }
    *bits = vector->values[--vector->length];
    return 1;
}

uint64_t necrosis_rt_pair_payload(int64_t found, uint64_t bits) {
    if (!found) {
        necrosis_rt_lesion_exit("lesion: accessed an absent Option payload");
    }
    return bits;
}

void necrosis_rt_str_vec_push(void *handle, const void *value) {
    vector_push(handle, (uintptr_t)value);
}

const void *necrosis_rt_str_vec_index(const void *handle, int64_t index) {
    return (const void *)(uintptr_t)vector_index(handle, index);
}

const void *necrosis_rt_str_vec_get(const void *handle, int64_t index) {
    return necrosis_rt_vec_get_tagged(handle, index, PAYLOAD_STR);
}

const void *necrosis_rt_str_vec_pop(void *handle) {
    return necrosis_rt_vec_pop_tagged(handle, PAYLOAD_STR);
}

int64_t necrosis_rt_option_is_some(const void *handle) {
    return object_kind(handle) != KIND_OPTION || ((const Option *)handle)->tag != 0;
}

uint64_t necrosis_rt_option_payload(const void *handle, int64_t tag) {
    if (object_kind(handle) != KIND_OPTION) {
        if (object_kind(handle) != option_kind(tag)) {
            necrosis_rt_lesion_exit("lesion: invalid native Option payload");
        }
        return (uintptr_t)handle;
    }
    const Option *option = handle;
    if (!option->tag) {
        necrosis_rt_lesion_exit("lesion: accessed an absent Option payload");
    }
    if (option->tag != tag) {
        necrosis_rt_lesion_exit("lesion: invalid native Option payload");
    }
    return option->bits;
}

int64_t necrosis_rt_option_int(const void *handle) {
    return (int64_t)necrosis_rt_option_payload(handle, PAYLOAD_INT);
}

typedef struct {
    uint64_t key;
    uint64_t value;
    uint32_t mark; /* Zero without a key. */
} MapEntry;

typedef struct {
    size_t length;
    size_t capacity;
    MapEntry *entries;
    int64_t key_tag;
    int64_t value_tag;
    Region *region;
    int64_t is_crowded; /* Zero, or one once the keys have crowded, which changes the hash of numbers. */
} Map;

/* Keys crowd if a new one is this many entries from where its search starts, or if after a
 * growth the keys are this many bytes for each from theirs, and `MAP_FAR` entries besides. */
enum { MAP_FAR = 64, MAP_TOGETHER = 12 };

/* The fraction of the golden ratio in 64 bits, which spreads keys that are close. */
#define MAP_SPREAD UINT64_C(0x9e3779b97f4a7c15)

void *necrosis_rt_map_new(int64_t key_tag, int64_t value_tag) {
    Map *map = object_alloc(sizeof(Map), KIND_MAP);
    *map = (Map){.key_tag = key_tag, .value_tag = value_tag};
    return map;
}

static uint64_t hash_mix(uint64_t hash, const unsigned char *bytes) {
    uint64_t word;
    memcpy(&word, bytes, sizeof(word));
    unsigned __int128 product = (unsigned __int128)(hash + word) * UINT64_C(0x9e3779b97f4a7c15);
    return (uint64_t)product + (uint64_t)(product >> 64);
}

/* Eight bytes at a time. The last eight overlap those before them, or the length. */
static uint64_t text_hash(const String *string) {
    _Static_assert(offsetof(String, bytes) == sizeof(uint64_t), "short texts are read with their length");
    const unsigned char *last = (const unsigned char *)string + string->length;
    uint64_t hash = string->length;
    for (const unsigned char *at = string->bytes; at < last; at += 8) {
        hash = hash_mix(hash, at);
    }
    return hash_mix(hash, last);
}

/* The mark of a text is a part of its hash, so that a search reads few other texts and a
 * map can grow without reading any. */
static uint32_t map_mark(const Map *map, uint64_t key) {
    return map->key_tag == PAYLOAD_STR
        ? (uint32_t)(text_hash((const String *)(uintptr_t)key) >> 32) | 1 : 1;
}

/* The entry where the search for a key starts.
 *
 * One product is fast, and spreads most keys well, but lets some crowd that are evenly far
 * apart. The upper half of a square depends on all bits, and not in proportion to the key.
 *
 * This and the search are inlined: clang would make calls of them, which cost much of the
 * time of a search. */
__attribute__((always_inline))
static inline size_t map_start(const Map *map, uint64_t key, uint32_t mark) {
    if (map->key_tag == PAYLOAD_STR) {
        return (mark >> 1) & (map->capacity - 1);
    }
    uint64_t hash = key * MAP_SPREAD;
    if (map->is_crowded) {
        hash = (hash + (uint64_t)(((unsigned __int128)hash * hash) >> 64)) * MAP_SPREAD;
    }
    return (size_t)(((unsigned __int128)hash * map->capacity) >> 64);
}

static int map_key_equal(const Map *map, const MapEntry *entry, uint64_t key, uint32_t mark) {
    return entry->key == key || (map->key_tag == PAYLOAD_STR && entry->mark == mark &&
        necrosis_rt_str_equal((const void *)(uintptr_t)entry->key, (const void *)(uintptr_t)key));
}

/* Capacity is a power of two and the table always has empty slots. */
__attribute__((always_inline))
static inline MapEntry *map_entry(const Map *map, uint64_t key, uint32_t mark) {
    size_t mask = map->capacity - 1;
    size_t index = map_start(map, key, mark);
    for (;;) {
        MapEntry *entry = &map->entries[index];
        if (!entry->mark || map_key_equal(map, entry, key, mark)) {
            return entry;
        }
        index = (index + 1) & mask;
    }
}

/* Moves all keys to this many new entries. The result is the sum of the entries between each
 * number and where its search starts, and 0 for texts. */
static size_t map_rebuild(Map *map, size_t capacity) {
    Map previous = *map;
    size_t bytes = capacity * sizeof(MapEntry);
    map->capacity = capacity;
    map->entries = buffer_alloc(map->region, bytes);
    memset(map->entries, 0, bytes);
    size_t mask = capacity - 1;
    size_t away = 0;
    for (size_t i = 0; i < previous.capacity; i++) {
        const MapEntry *entry = &previous.entries[i];
        if (entry->mark) {
            /* All keys differ, so the first free entry is the right one. */
            size_t start = map_start(map, entry->key, entry->mark);
            size_t index = start;
            while (map->entries[index].mark) {
                index = (index + 1) & mask;
            }
            if (map->key_tag != PAYLOAD_STR) {
                away += (index - start) & mask;
            }
            map->entries[index] = *entry;
        }
    }
    buffer_free(map->region, previous.entries, previous.capacity * sizeof(MapEntry));
    return away;
}

__attribute__((cold, noinline))
static void map_grow(Map *map) {
    if (map->capacity > SIZE_MAX / sizeof(MapEntry) / 2) {
        necrosis_rt_lesion_exit("lesion: map is too large");
    }
    size_t capacity = map->capacity ? map->capacity * 2 : 8;
    size_t away = map_rebuild(map, capacity);
    if (away * sizeof(MapEntry) > map->length * MAP_TOGETHER + MAP_FAR * sizeof(MapEntry) && !map->is_crowded) {
        map->is_crowded = 1;
        map_rebuild(map, capacity);
    }
}

static int64_t map_store(Map *map, uint64_t key, uint64_t value) {
    if (!map->capacity) {
        map_grow(map);
    }
    uint32_t mark = map_mark(map, key);
    MapEntry *entry = map_entry(map, key, mark);
    if (entry->mark) {
        uint64_t replaced = entry->value;
        entry->value = value;
        release_payload(map->key_tag, key);
        release_payload(map->value_tag, replaced);
        return 0;
    }
    if (map->length == map->capacity / 2) {
        map_grow(map);
        entry = map_entry(map, key, mark);
    }
    *entry = (MapEntry){.key = key, .value = value, .mark = mark};
    map->length++;
    /* Keys that crowd may arrive long after the last growth. */
    if (map->key_tag != PAYLOAD_STR && !map->is_crowded) {
        size_t past = (size_t)(entry - map->entries) - map_start(map, key, mark);
        if ((past & (map->capacity - 1)) > MAP_FAR) {
            map->is_crowded = 1;
            map_rebuild(map, map->capacity);
        }
    }
    return 1;
}

void necrosis_rt_map_insert(void *handle, uint64_t key, uint64_t value) {
    map_store(handle, key, value);
}

static const MapEntry *map_lookup(const Map *map, uint64_t key) {
    if (!map->capacity) {
        return NULL;
    }
    const MapEntry *entry = map_entry(map, key, map_mark(map, key));
    return entry->mark ? entry : NULL;
}

const void *necrosis_rt_map_get(const void *handle, uint64_t key, int64_t value_tag) {
    const MapEntry *entry = map_lookup(handle, key);
    return entry ? option_copy(value_tag, entry->value) : none;
}

int64_t necrosis_rt_map_find(const void *handle, uint64_t key, uint64_t *bits) {
    const MapEntry *entry = map_lookup(handle, key);
    if (!entry) {
        return 0;
    }
    *bits = entry->value;
    return 1;
}

int64_t necrosis_rt_map_len(const void *handle) {
    const Map *map = handle;
    return (int64_t)map->length;
}

int64_t necrosis_rt_set_insert(void *handle, uint64_t key) {
    return map_store(handle, key, 0);
}

int64_t necrosis_rt_set_contains(const void *handle, uint64_t key) {
    return map_lookup(handle, key) != NULL;
}

typedef struct {
    size_t head;
    size_t length;
    size_t capacity;
    uint64_t *values;
    int64_t tag;
    Region *region;
} Queue;

void *necrosis_rt_queue_new(int64_t tag) {
    Queue *queue = object_alloc(sizeof(Queue), KIND_QUEUE);
    *queue = (Queue){.tag = tag};
    return queue;
}

/* The capacity is a power of two, and not zero. */
static size_t queue_place(const Queue *queue, size_t distance) {
    return (queue->head + distance) & (queue->capacity - 1);
}

/* Not inlined, so that the rest of a push is small enough to be. */
__attribute__((cold, noinline))
static void queue_grow(Queue *queue) {
    if (queue->capacity > SIZE_MAX / sizeof(uint64_t) / 2) {
        necrosis_rt_lesion_exit("lesion: queue is too large");
    }
    size_t capacity = queue->capacity ? queue->capacity * 2 : 4;
    uint64_t *values = buffer_alloc(queue->region, capacity * sizeof(uint64_t));
    for (size_t i = 0; i < queue->length; i++) {
        values[i] = queue->values[queue_place(queue, i)];
    }
    buffer_free(queue->region, queue->values, queue->capacity * sizeof(uint64_t));
    queue->values = values;
    queue->head = 0;
    queue->capacity = capacity;
}

void necrosis_rt_queue_push(void *handle, uint64_t value) {
    Queue *queue = handle;
    if (queue->length == queue->capacity) {
        queue_grow(queue);
    }
    queue->values[queue_place(queue, queue->length)] = value;
    queue->length++;
}

int64_t necrosis_rt_queue_first(const void *handle, uint64_t *bits) {
    const Queue *queue = handle;
    if (!queue->length) {
        return 0;
    }
    *bits = queue->values[queue->head];
    return 1;
}

int64_t necrosis_rt_queue_take(void *handle, uint64_t *bits) {
    Queue *queue = handle;
    if (!necrosis_rt_queue_first(queue, bits)) {
        return 0;
    }
    queue->head = queue_place(queue, 1);
    queue->length--;
    return 1;
}

const void *necrosis_rt_queue_pop_tagged(void *handle, int64_t tag) {
    uint64_t value;
    return necrosis_rt_queue_take(handle, &value) ? necrosis_rt_option_wrap(tag, value) : none;
}

const void *necrosis_rt_queue_peek_tagged(const void *handle, int64_t tag) {
    const Queue *queue = handle;
    return queue->length ? option_copy(tag, queue->values[queue->head]) : none;
}

int64_t necrosis_rt_queue_len(const void *handle) {
    const Queue *queue = handle;
    return (int64_t)queue->length;
}

const void *necrosis_rt_queue_pop(void *handle) {
    return necrosis_rt_queue_pop_tagged(handle, PAYLOAD_INT);
}

const void *necrosis_rt_queue_peek(const void *handle) {
    return necrosis_rt_queue_peek_tagged(handle, PAYLOAD_INT);
}

static void copy_map(Map *copy, const Map *source, Region *region) {
    *copy = *source;
    copy->region = region;
    if (source->capacity) {
        size_t bytes = source->capacity * sizeof(*source->entries);
        copy->entries = buffer_alloc(region, bytes);
        memcpy(copy->entries, source->entries, bytes);
        retain_children(copy, KIND_MAP);
    }
}

void *necrosis_rt_own_map(const Map *source) {
    OwnerAllocation *owner = new_owner(sizeof(Map), KIND_MAP);
    copy_map(owner->value, source, &owner->region);
    return owner;
}

void *necrosis_rt_new_owned_map(int64_t key_tag, int64_t value_tag) {
    OwnerAllocation *owner = new_owner(sizeof(Map), KIND_MAP);
    *(Map *)owner->value = (Map){
        .key_tag = key_tag,
        .value_tag = value_tag,
        .region = &owner->region,
    };
    return owner;
}

void *necrosis_rt_read_owned_map(const OwnerAllocation *owner) {
    Map *copy = object_alloc(sizeof(Map), KIND_MAP);
    copy_map(copy, owner->value, NULL);
    return copy;
}

static void copy_queue(Queue *copy, const Queue *source, Region *region) {
    *copy = (Queue){
        .length = source->length,
        .capacity = source->capacity,
        .tag = source->tag,
        .region = region,
    };
    if (source->capacity) {
        copy->values = buffer_alloc(region, source->capacity * sizeof(*source->values));
        for (size_t i = 0; i < source->length; i++) {
            copy->values[i] = source->values[queue_place(source, i)];
        }
        retain_children(copy, KIND_QUEUE);
    }
}

void *necrosis_rt_own_queue(const Queue *source) {
    OwnerAllocation *owner = new_owner(sizeof(Queue), KIND_QUEUE);
    copy_queue(owner->value, source, &owner->region);
    return owner;
}

void *necrosis_rt_new_owned_queue(int64_t tag) {
    OwnerAllocation *owner = new_owner(sizeof(Queue), KIND_QUEUE);
    *(Queue *)owner->value = (Queue){.tag = tag, .region = &owner->region};
    return owner;
}

void *necrosis_rt_read_owned_queue(const OwnerAllocation *owner) {
    Queue *copy = object_alloc(sizeof(Queue), KIND_QUEUE);
    copy_queue(copy, owner->value, NULL);
    return copy;
}

static const uint32_t whitespace_table[] = {
    0x9,
    0xa,
    0xb,
    0xc,
    0xd,
    0x20,
    0x85,
    0xa0,
    0x1680,
    0x2000,
    0x2001,
    0x2002,
    0x2003,
    0x2004,
    0x2005,
    0x2006,
    0x2007,
    0x2008,
    0x2009,
    0x200a,
    0x2028,
    0x2029,
    0x202f,
    0x205f,
    0x3000,
};
struct UppercaseMapping { uint32_t code; uint8_t length; unsigned char bytes[6]; };
static const struct UppercaseMapping uppercase_table[] = {
    {0x61, 1, {0x41,}},
    {0x62, 1, {0x42,}},
    {0x63, 1, {0x43,}},
    {0x64, 1, {0x44,}},
    {0x65, 1, {0x45,}},
    {0x66, 1, {0x46,}},
    {0x67, 1, {0x47,}},
    {0x68, 1, {0x48,}},
    {0x69, 1, {0x49,}},
    {0x6a, 1, {0x4a,}},
    {0x6b, 1, {0x4b,}},
    {0x6c, 1, {0x4c,}},
    {0x6d, 1, {0x4d,}},
    {0x6e, 1, {0x4e,}},
    {0x6f, 1, {0x4f,}},
    {0x70, 1, {0x50,}},
    {0x71, 1, {0x51,}},
    {0x72, 1, {0x52,}},
    {0x73, 1, {0x53,}},
    {0x74, 1, {0x54,}},
    {0x75, 1, {0x55,}},
    {0x76, 1, {0x56,}},
    {0x77, 1, {0x57,}},
    {0x78, 1, {0x58,}},
    {0x79, 1, {0x59,}},
    {0x7a, 1, {0x5a,}},
    {0xb5, 2, {0xce,0x9c,}},
    {0xdf, 2, {0x53,0x53,}},
    {0xe0, 2, {0xc3,0x80,}},
    {0xe1, 2, {0xc3,0x81,}},
    {0xe2, 2, {0xc3,0x82,}},
    {0xe3, 2, {0xc3,0x83,}},
    {0xe4, 2, {0xc3,0x84,}},
    {0xe5, 2, {0xc3,0x85,}},
    {0xe6, 2, {0xc3,0x86,}},
    {0xe7, 2, {0xc3,0x87,}},
    {0xe8, 2, {0xc3,0x88,}},
    {0xe9, 2, {0xc3,0x89,}},
    {0xea, 2, {0xc3,0x8a,}},
    {0xeb, 2, {0xc3,0x8b,}},
    {0xec, 2, {0xc3,0x8c,}},
    {0xed, 2, {0xc3,0x8d,}},
    {0xee, 2, {0xc3,0x8e,}},
    {0xef, 2, {0xc3,0x8f,}},
    {0xf0, 2, {0xc3,0x90,}},
    {0xf1, 2, {0xc3,0x91,}},
    {0xf2, 2, {0xc3,0x92,}},
    {0xf3, 2, {0xc3,0x93,}},
    {0xf4, 2, {0xc3,0x94,}},
    {0xf5, 2, {0xc3,0x95,}},
    {0xf6, 2, {0xc3,0x96,}},
    {0xf8, 2, {0xc3,0x98,}},
    {0xf9, 2, {0xc3,0x99,}},
    {0xfa, 2, {0xc3,0x9a,}},
    {0xfb, 2, {0xc3,0x9b,}},
    {0xfc, 2, {0xc3,0x9c,}},
    {0xfd, 2, {0xc3,0x9d,}},
    {0xfe, 2, {0xc3,0x9e,}},
    {0xff, 2, {0xc5,0xb8,}},
    {0x101, 2, {0xc4,0x80,}},
    {0x103, 2, {0xc4,0x82,}},
    {0x105, 2, {0xc4,0x84,}},
    {0x107, 2, {0xc4,0x86,}},
    {0x109, 2, {0xc4,0x88,}},
    {0x10b, 2, {0xc4,0x8a,}},
    {0x10d, 2, {0xc4,0x8c,}},
    {0x10f, 2, {0xc4,0x8e,}},
    {0x111, 2, {0xc4,0x90,}},
    {0x113, 2, {0xc4,0x92,}},
    {0x115, 2, {0xc4,0x94,}},
    {0x117, 2, {0xc4,0x96,}},
    {0x119, 2, {0xc4,0x98,}},
    {0x11b, 2, {0xc4,0x9a,}},
    {0x11d, 2, {0xc4,0x9c,}},
    {0x11f, 2, {0xc4,0x9e,}},
    {0x121, 2, {0xc4,0xa0,}},
    {0x123, 2, {0xc4,0xa2,}},
    {0x125, 2, {0xc4,0xa4,}},
    {0x127, 2, {0xc4,0xa6,}},
    {0x129, 2, {0xc4,0xa8,}},
    {0x12b, 2, {0xc4,0xaa,}},
    {0x12d, 2, {0xc4,0xac,}},
    {0x12f, 2, {0xc4,0xae,}},
    {0x131, 1, {0x49,}},
    {0x133, 2, {0xc4,0xb2,}},
    {0x135, 2, {0xc4,0xb4,}},
    {0x137, 2, {0xc4,0xb6,}},
    {0x13a, 2, {0xc4,0xb9,}},
    {0x13c, 2, {0xc4,0xbb,}},
    {0x13e, 2, {0xc4,0xbd,}},
    {0x140, 2, {0xc4,0xbf,}},
    {0x142, 2, {0xc5,0x81,}},
    {0x144, 2, {0xc5,0x83,}},
    {0x146, 2, {0xc5,0x85,}},
    {0x148, 2, {0xc5,0x87,}},
    {0x149, 3, {0xca,0xbc,0x4e,}},
    {0x14b, 2, {0xc5,0x8a,}},
    {0x14d, 2, {0xc5,0x8c,}},
    {0x14f, 2, {0xc5,0x8e,}},
    {0x151, 2, {0xc5,0x90,}},
    {0x153, 2, {0xc5,0x92,}},
    {0x155, 2, {0xc5,0x94,}},
    {0x157, 2, {0xc5,0x96,}},
    {0x159, 2, {0xc5,0x98,}},
    {0x15b, 2, {0xc5,0x9a,}},
    {0x15d, 2, {0xc5,0x9c,}},
    {0x15f, 2, {0xc5,0x9e,}},
    {0x161, 2, {0xc5,0xa0,}},
    {0x163, 2, {0xc5,0xa2,}},
    {0x165, 2, {0xc5,0xa4,}},
    {0x167, 2, {0xc5,0xa6,}},
    {0x169, 2, {0xc5,0xa8,}},
    {0x16b, 2, {0xc5,0xaa,}},
    {0x16d, 2, {0xc5,0xac,}},
    {0x16f, 2, {0xc5,0xae,}},
    {0x171, 2, {0xc5,0xb0,}},
    {0x173, 2, {0xc5,0xb2,}},
    {0x175, 2, {0xc5,0xb4,}},
    {0x177, 2, {0xc5,0xb6,}},
    {0x17a, 2, {0xc5,0xb9,}},
    {0x17c, 2, {0xc5,0xbb,}},
    {0x17e, 2, {0xc5,0xbd,}},
    {0x17f, 1, {0x53,}},
    {0x180, 2, {0xc9,0x83,}},
    {0x183, 2, {0xc6,0x82,}},
    {0x185, 2, {0xc6,0x84,}},
    {0x188, 2, {0xc6,0x87,}},
    {0x18c, 2, {0xc6,0x8b,}},
    {0x192, 2, {0xc6,0x91,}},
    {0x195, 2, {0xc7,0xb6,}},
    {0x199, 2, {0xc6,0x98,}},
    {0x19a, 2, {0xc8,0xbd,}},
    {0x19e, 2, {0xc8,0xa0,}},
    {0x1a1, 2, {0xc6,0xa0,}},
    {0x1a3, 2, {0xc6,0xa2,}},
    {0x1a5, 2, {0xc6,0xa4,}},
    {0x1a8, 2, {0xc6,0xa7,}},
    {0x1ad, 2, {0xc6,0xac,}},
    {0x1b0, 2, {0xc6,0xaf,}},
    {0x1b4, 2, {0xc6,0xb3,}},
    {0x1b6, 2, {0xc6,0xb5,}},
    {0x1b9, 2, {0xc6,0xb8,}},
    {0x1bd, 2, {0xc6,0xbc,}},
    {0x1bf, 2, {0xc7,0xb7,}},
    {0x1c5, 2, {0xc7,0x84,}},
    {0x1c6, 2, {0xc7,0x84,}},
    {0x1c8, 2, {0xc7,0x87,}},
    {0x1c9, 2, {0xc7,0x87,}},
    {0x1cb, 2, {0xc7,0x8a,}},
    {0x1cc, 2, {0xc7,0x8a,}},
    {0x1ce, 2, {0xc7,0x8d,}},
    {0x1d0, 2, {0xc7,0x8f,}},
    {0x1d2, 2, {0xc7,0x91,}},
    {0x1d4, 2, {0xc7,0x93,}},
    {0x1d6, 2, {0xc7,0x95,}},
    {0x1d8, 2, {0xc7,0x97,}},
    {0x1da, 2, {0xc7,0x99,}},
    {0x1dc, 2, {0xc7,0x9b,}},
    {0x1dd, 2, {0xc6,0x8e,}},
    {0x1df, 2, {0xc7,0x9e,}},
    {0x1e1, 2, {0xc7,0xa0,}},
    {0x1e3, 2, {0xc7,0xa2,}},
    {0x1e5, 2, {0xc7,0xa4,}},
    {0x1e7, 2, {0xc7,0xa6,}},
    {0x1e9, 2, {0xc7,0xa8,}},
    {0x1eb, 2, {0xc7,0xaa,}},
    {0x1ed, 2, {0xc7,0xac,}},
    {0x1ef, 2, {0xc7,0xae,}},
    {0x1f0, 3, {0x4a,0xcc,0x8c,}},
    {0x1f2, 2, {0xc7,0xb1,}},
    {0x1f3, 2, {0xc7,0xb1,}},
    {0x1f5, 2, {0xc7,0xb4,}},
    {0x1f9, 2, {0xc7,0xb8,}},
    {0x1fb, 2, {0xc7,0xba,}},
    {0x1fd, 2, {0xc7,0xbc,}},
    {0x1ff, 2, {0xc7,0xbe,}},
    {0x201, 2, {0xc8,0x80,}},
    {0x203, 2, {0xc8,0x82,}},
    {0x205, 2, {0xc8,0x84,}},
    {0x207, 2, {0xc8,0x86,}},
    {0x209, 2, {0xc8,0x88,}},
    {0x20b, 2, {0xc8,0x8a,}},
    {0x20d, 2, {0xc8,0x8c,}},
    {0x20f, 2, {0xc8,0x8e,}},
    {0x211, 2, {0xc8,0x90,}},
    {0x213, 2, {0xc8,0x92,}},
    {0x215, 2, {0xc8,0x94,}},
    {0x217, 2, {0xc8,0x96,}},
    {0x219, 2, {0xc8,0x98,}},
    {0x21b, 2, {0xc8,0x9a,}},
    {0x21d, 2, {0xc8,0x9c,}},
    {0x21f, 2, {0xc8,0x9e,}},
    {0x223, 2, {0xc8,0xa2,}},
    {0x225, 2, {0xc8,0xa4,}},
    {0x227, 2, {0xc8,0xa6,}},
    {0x229, 2, {0xc8,0xa8,}},
    {0x22b, 2, {0xc8,0xaa,}},
    {0x22d, 2, {0xc8,0xac,}},
    {0x22f, 2, {0xc8,0xae,}},
    {0x231, 2, {0xc8,0xb0,}},
    {0x233, 2, {0xc8,0xb2,}},
    {0x23c, 2, {0xc8,0xbb,}},
    {0x23f, 3, {0xe2,0xb1,0xbe,}},
    {0x240, 3, {0xe2,0xb1,0xbf,}},
    {0x242, 2, {0xc9,0x81,}},
    {0x247, 2, {0xc9,0x86,}},
    {0x249, 2, {0xc9,0x88,}},
    {0x24b, 2, {0xc9,0x8a,}},
    {0x24d, 2, {0xc9,0x8c,}},
    {0x24f, 2, {0xc9,0x8e,}},
    {0x250, 3, {0xe2,0xb1,0xaf,}},
    {0x251, 3, {0xe2,0xb1,0xad,}},
    {0x252, 3, {0xe2,0xb1,0xb0,}},
    {0x253, 2, {0xc6,0x81,}},
    {0x254, 2, {0xc6,0x86,}},
    {0x256, 2, {0xc6,0x89,}},
    {0x257, 2, {0xc6,0x8a,}},
    {0x259, 2, {0xc6,0x8f,}},
    {0x25b, 2, {0xc6,0x90,}},
    {0x25c, 3, {0xea,0x9e,0xab,}},
    {0x260, 2, {0xc6,0x93,}},
    {0x261, 3, {0xea,0x9e,0xac,}},
    {0x263, 2, {0xc6,0x94,}},
    {0x265, 3, {0xea,0x9e,0x8d,}},
    {0x266, 3, {0xea,0x9e,0xaa,}},
    {0x268, 2, {0xc6,0x97,}},
    {0x269, 2, {0xc6,0x96,}},
    {0x26a, 3, {0xea,0x9e,0xae,}},
    {0x26b, 3, {0xe2,0xb1,0xa2,}},
    {0x26c, 3, {0xea,0x9e,0xad,}},
    {0x26f, 2, {0xc6,0x9c,}},
    {0x271, 3, {0xe2,0xb1,0xae,}},
    {0x272, 2, {0xc6,0x9d,}},
    {0x275, 2, {0xc6,0x9f,}},
    {0x27d, 3, {0xe2,0xb1,0xa4,}},
    {0x280, 2, {0xc6,0xa6,}},
    {0x282, 3, {0xea,0x9f,0x85,}},
    {0x283, 2, {0xc6,0xa9,}},
    {0x287, 3, {0xea,0x9e,0xb1,}},
    {0x288, 2, {0xc6,0xae,}},
    {0x289, 2, {0xc9,0x84,}},
    {0x28a, 2, {0xc6,0xb1,}},
    {0x28b, 2, {0xc6,0xb2,}},
    {0x28c, 2, {0xc9,0x85,}},
    {0x292, 2, {0xc6,0xb7,}},
    {0x29d, 3, {0xea,0x9e,0xb2,}},
    {0x29e, 3, {0xea,0x9e,0xb0,}},
    {0x345, 2, {0xce,0x99,}},
    {0x371, 2, {0xcd,0xb0,}},
    {0x373, 2, {0xcd,0xb2,}},
    {0x377, 2, {0xcd,0xb6,}},
    {0x37b, 2, {0xcf,0xbd,}},
    {0x37c, 2, {0xcf,0xbe,}},
    {0x37d, 2, {0xcf,0xbf,}},
    {0x390, 6, {0xce,0x99,0xcc,0x88,0xcc,0x81,}},
    {0x3ac, 2, {0xce,0x86,}},
    {0x3ad, 2, {0xce,0x88,}},
    {0x3ae, 2, {0xce,0x89,}},
    {0x3af, 2, {0xce,0x8a,}},
    {0x3b0, 6, {0xce,0xa5,0xcc,0x88,0xcc,0x81,}},
    {0x3b1, 2, {0xce,0x91,}},
    {0x3b2, 2, {0xce,0x92,}},
    {0x3b3, 2, {0xce,0x93,}},
    {0x3b4, 2, {0xce,0x94,}},
    {0x3b5, 2, {0xce,0x95,}},
    {0x3b6, 2, {0xce,0x96,}},
    {0x3b7, 2, {0xce,0x97,}},
    {0x3b8, 2, {0xce,0x98,}},
    {0x3b9, 2, {0xce,0x99,}},
    {0x3ba, 2, {0xce,0x9a,}},
    {0x3bb, 2, {0xce,0x9b,}},
    {0x3bc, 2, {0xce,0x9c,}},
    {0x3bd, 2, {0xce,0x9d,}},
    {0x3be, 2, {0xce,0x9e,}},
    {0x3bf, 2, {0xce,0x9f,}},
    {0x3c0, 2, {0xce,0xa0,}},
    {0x3c1, 2, {0xce,0xa1,}},
    {0x3c2, 2, {0xce,0xa3,}},
    {0x3c3, 2, {0xce,0xa3,}},
    {0x3c4, 2, {0xce,0xa4,}},
    {0x3c5, 2, {0xce,0xa5,}},
    {0x3c6, 2, {0xce,0xa6,}},
    {0x3c7, 2, {0xce,0xa7,}},
    {0x3c8, 2, {0xce,0xa8,}},
    {0x3c9, 2, {0xce,0xa9,}},
    {0x3ca, 2, {0xce,0xaa,}},
    {0x3cb, 2, {0xce,0xab,}},
    {0x3cc, 2, {0xce,0x8c,}},
    {0x3cd, 2, {0xce,0x8e,}},
    {0x3ce, 2, {0xce,0x8f,}},
    {0x3d0, 2, {0xce,0x92,}},
    {0x3d1, 2, {0xce,0x98,}},
    {0x3d5, 2, {0xce,0xa6,}},
    {0x3d6, 2, {0xce,0xa0,}},
    {0x3d7, 2, {0xcf,0x8f,}},
    {0x3d9, 2, {0xcf,0x98,}},
    {0x3db, 2, {0xcf,0x9a,}},
    {0x3dd, 2, {0xcf,0x9c,}},
    {0x3df, 2, {0xcf,0x9e,}},
    {0x3e1, 2, {0xcf,0xa0,}},
    {0x3e3, 2, {0xcf,0xa2,}},
    {0x3e5, 2, {0xcf,0xa4,}},
    {0x3e7, 2, {0xcf,0xa6,}},
    {0x3e9, 2, {0xcf,0xa8,}},
    {0x3eb, 2, {0xcf,0xaa,}},
    {0x3ed, 2, {0xcf,0xac,}},
    {0x3ef, 2, {0xcf,0xae,}},
    {0x3f0, 2, {0xce,0x9a,}},
    {0x3f1, 2, {0xce,0xa1,}},
    {0x3f2, 2, {0xcf,0xb9,}},
    {0x3f3, 2, {0xcd,0xbf,}},
    {0x3f5, 2, {0xce,0x95,}},
    {0x3f8, 2, {0xcf,0xb7,}},
    {0x3fb, 2, {0xcf,0xba,}},
    {0x430, 2, {0xd0,0x90,}},
    {0x431, 2, {0xd0,0x91,}},
    {0x432, 2, {0xd0,0x92,}},
    {0x433, 2, {0xd0,0x93,}},
    {0x434, 2, {0xd0,0x94,}},
    {0x435, 2, {0xd0,0x95,}},
    {0x436, 2, {0xd0,0x96,}},
    {0x437, 2, {0xd0,0x97,}},
    {0x438, 2, {0xd0,0x98,}},
    {0x439, 2, {0xd0,0x99,}},
    {0x43a, 2, {0xd0,0x9a,}},
    {0x43b, 2, {0xd0,0x9b,}},
    {0x43c, 2, {0xd0,0x9c,}},
    {0x43d, 2, {0xd0,0x9d,}},
    {0x43e, 2, {0xd0,0x9e,}},
    {0x43f, 2, {0xd0,0x9f,}},
    {0x440, 2, {0xd0,0xa0,}},
    {0x441, 2, {0xd0,0xa1,}},
    {0x442, 2, {0xd0,0xa2,}},
    {0x443, 2, {0xd0,0xa3,}},
    {0x444, 2, {0xd0,0xa4,}},
    {0x445, 2, {0xd0,0xa5,}},
    {0x446, 2, {0xd0,0xa6,}},
    {0x447, 2, {0xd0,0xa7,}},
    {0x448, 2, {0xd0,0xa8,}},
    {0x449, 2, {0xd0,0xa9,}},
    {0x44a, 2, {0xd0,0xaa,}},
    {0x44b, 2, {0xd0,0xab,}},
    {0x44c, 2, {0xd0,0xac,}},
    {0x44d, 2, {0xd0,0xad,}},
    {0x44e, 2, {0xd0,0xae,}},
    {0x44f, 2, {0xd0,0xaf,}},
    {0x450, 2, {0xd0,0x80,}},
    {0x451, 2, {0xd0,0x81,}},
    {0x452, 2, {0xd0,0x82,}},
    {0x453, 2, {0xd0,0x83,}},
    {0x454, 2, {0xd0,0x84,}},
    {0x455, 2, {0xd0,0x85,}},
    {0x456, 2, {0xd0,0x86,}},
    {0x457, 2, {0xd0,0x87,}},
    {0x458, 2, {0xd0,0x88,}},
    {0x459, 2, {0xd0,0x89,}},
    {0x45a, 2, {0xd0,0x8a,}},
    {0x45b, 2, {0xd0,0x8b,}},
    {0x45c, 2, {0xd0,0x8c,}},
    {0x45d, 2, {0xd0,0x8d,}},
    {0x45e, 2, {0xd0,0x8e,}},
    {0x45f, 2, {0xd0,0x8f,}},
    {0x461, 2, {0xd1,0xa0,}},
    {0x463, 2, {0xd1,0xa2,}},
    {0x465, 2, {0xd1,0xa4,}},
    {0x467, 2, {0xd1,0xa6,}},
    {0x469, 2, {0xd1,0xa8,}},
    {0x46b, 2, {0xd1,0xaa,}},
    {0x46d, 2, {0xd1,0xac,}},
    {0x46f, 2, {0xd1,0xae,}},
    {0x471, 2, {0xd1,0xb0,}},
    {0x473, 2, {0xd1,0xb2,}},
    {0x475, 2, {0xd1,0xb4,}},
    {0x477, 2, {0xd1,0xb6,}},
    {0x479, 2, {0xd1,0xb8,}},
    {0x47b, 2, {0xd1,0xba,}},
    {0x47d, 2, {0xd1,0xbc,}},
    {0x47f, 2, {0xd1,0xbe,}},
    {0x481, 2, {0xd2,0x80,}},
    {0x48b, 2, {0xd2,0x8a,}},
    {0x48d, 2, {0xd2,0x8c,}},
    {0x48f, 2, {0xd2,0x8e,}},
    {0x491, 2, {0xd2,0x90,}},
    {0x493, 2, {0xd2,0x92,}},
    {0x495, 2, {0xd2,0x94,}},
    {0x497, 2, {0xd2,0x96,}},
    {0x499, 2, {0xd2,0x98,}},
    {0x49b, 2, {0xd2,0x9a,}},
    {0x49d, 2, {0xd2,0x9c,}},
    {0x49f, 2, {0xd2,0x9e,}},
    {0x4a1, 2, {0xd2,0xa0,}},
    {0x4a3, 2, {0xd2,0xa2,}},
    {0x4a5, 2, {0xd2,0xa4,}},
    {0x4a7, 2, {0xd2,0xa6,}},
    {0x4a9, 2, {0xd2,0xa8,}},
    {0x4ab, 2, {0xd2,0xaa,}},
    {0x4ad, 2, {0xd2,0xac,}},
    {0x4af, 2, {0xd2,0xae,}},
    {0x4b1, 2, {0xd2,0xb0,}},
    {0x4b3, 2, {0xd2,0xb2,}},
    {0x4b5, 2, {0xd2,0xb4,}},
    {0x4b7, 2, {0xd2,0xb6,}},
    {0x4b9, 2, {0xd2,0xb8,}},
    {0x4bb, 2, {0xd2,0xba,}},
    {0x4bd, 2, {0xd2,0xbc,}},
    {0x4bf, 2, {0xd2,0xbe,}},
    {0x4c2, 2, {0xd3,0x81,}},
    {0x4c4, 2, {0xd3,0x83,}},
    {0x4c6, 2, {0xd3,0x85,}},
    {0x4c8, 2, {0xd3,0x87,}},
    {0x4ca, 2, {0xd3,0x89,}},
    {0x4cc, 2, {0xd3,0x8b,}},
    {0x4ce, 2, {0xd3,0x8d,}},
    {0x4cf, 2, {0xd3,0x80,}},
    {0x4d1, 2, {0xd3,0x90,}},
    {0x4d3, 2, {0xd3,0x92,}},
    {0x4d5, 2, {0xd3,0x94,}},
    {0x4d7, 2, {0xd3,0x96,}},
    {0x4d9, 2, {0xd3,0x98,}},
    {0x4db, 2, {0xd3,0x9a,}},
    {0x4dd, 2, {0xd3,0x9c,}},
    {0x4df, 2, {0xd3,0x9e,}},
    {0x4e1, 2, {0xd3,0xa0,}},
    {0x4e3, 2, {0xd3,0xa2,}},
    {0x4e5, 2, {0xd3,0xa4,}},
    {0x4e7, 2, {0xd3,0xa6,}},
    {0x4e9, 2, {0xd3,0xa8,}},
    {0x4eb, 2, {0xd3,0xaa,}},
    {0x4ed, 2, {0xd3,0xac,}},
    {0x4ef, 2, {0xd3,0xae,}},
    {0x4f1, 2, {0xd3,0xb0,}},
    {0x4f3, 2, {0xd3,0xb2,}},
    {0x4f5, 2, {0xd3,0xb4,}},
    {0x4f7, 2, {0xd3,0xb6,}},
    {0x4f9, 2, {0xd3,0xb8,}},
    {0x4fb, 2, {0xd3,0xba,}},
    {0x4fd, 2, {0xd3,0xbc,}},
    {0x4ff, 2, {0xd3,0xbe,}},
    {0x501, 2, {0xd4,0x80,}},
    {0x503, 2, {0xd4,0x82,}},
    {0x505, 2, {0xd4,0x84,}},
    {0x507, 2, {0xd4,0x86,}},
    {0x509, 2, {0xd4,0x88,}},
    {0x50b, 2, {0xd4,0x8a,}},
    {0x50d, 2, {0xd4,0x8c,}},
    {0x50f, 2, {0xd4,0x8e,}},
    {0x511, 2, {0xd4,0x90,}},
    {0x513, 2, {0xd4,0x92,}},
    {0x515, 2, {0xd4,0x94,}},
    {0x517, 2, {0xd4,0x96,}},
    {0x519, 2, {0xd4,0x98,}},
    {0x51b, 2, {0xd4,0x9a,}},
    {0x51d, 2, {0xd4,0x9c,}},
    {0x51f, 2, {0xd4,0x9e,}},
    {0x521, 2, {0xd4,0xa0,}},
    {0x523, 2, {0xd4,0xa2,}},
    {0x525, 2, {0xd4,0xa4,}},
    {0x527, 2, {0xd4,0xa6,}},
    {0x529, 2, {0xd4,0xa8,}},
    {0x52b, 2, {0xd4,0xaa,}},
    {0x52d, 2, {0xd4,0xac,}},
    {0x52f, 2, {0xd4,0xae,}},
    {0x561, 2, {0xd4,0xb1,}},
    {0x562, 2, {0xd4,0xb2,}},
    {0x563, 2, {0xd4,0xb3,}},
    {0x564, 2, {0xd4,0xb4,}},
    {0x565, 2, {0xd4,0xb5,}},
    {0x566, 2, {0xd4,0xb6,}},
    {0x567, 2, {0xd4,0xb7,}},
    {0x568, 2, {0xd4,0xb8,}},
    {0x569, 2, {0xd4,0xb9,}},
    {0x56a, 2, {0xd4,0xba,}},
    {0x56b, 2, {0xd4,0xbb,}},
    {0x56c, 2, {0xd4,0xbc,}},
    {0x56d, 2, {0xd4,0xbd,}},
    {0x56e, 2, {0xd4,0xbe,}},
    {0x56f, 2, {0xd4,0xbf,}},
    {0x570, 2, {0xd5,0x80,}},
    {0x571, 2, {0xd5,0x81,}},
    {0x572, 2, {0xd5,0x82,}},
    {0x573, 2, {0xd5,0x83,}},
    {0x574, 2, {0xd5,0x84,}},
    {0x575, 2, {0xd5,0x85,}},
    {0x576, 2, {0xd5,0x86,}},
    {0x577, 2, {0xd5,0x87,}},
    {0x578, 2, {0xd5,0x88,}},
    {0x579, 2, {0xd5,0x89,}},
    {0x57a, 2, {0xd5,0x8a,}},
    {0x57b, 2, {0xd5,0x8b,}},
    {0x57c, 2, {0xd5,0x8c,}},
    {0x57d, 2, {0xd5,0x8d,}},
    {0x57e, 2, {0xd5,0x8e,}},
    {0x57f, 2, {0xd5,0x8f,}},
    {0x580, 2, {0xd5,0x90,}},
    {0x581, 2, {0xd5,0x91,}},
    {0x582, 2, {0xd5,0x92,}},
    {0x583, 2, {0xd5,0x93,}},
    {0x584, 2, {0xd5,0x94,}},
    {0x585, 2, {0xd5,0x95,}},
    {0x586, 2, {0xd5,0x96,}},
    {0x587, 4, {0xd4,0xb5,0xd5,0x92,}},
    {0x10d0, 3, {0xe1,0xb2,0x90,}},
    {0x10d1, 3, {0xe1,0xb2,0x91,}},
    {0x10d2, 3, {0xe1,0xb2,0x92,}},
    {0x10d3, 3, {0xe1,0xb2,0x93,}},
    {0x10d4, 3, {0xe1,0xb2,0x94,}},
    {0x10d5, 3, {0xe1,0xb2,0x95,}},
    {0x10d6, 3, {0xe1,0xb2,0x96,}},
    {0x10d7, 3, {0xe1,0xb2,0x97,}},
    {0x10d8, 3, {0xe1,0xb2,0x98,}},
    {0x10d9, 3, {0xe1,0xb2,0x99,}},
    {0x10da, 3, {0xe1,0xb2,0x9a,}},
    {0x10db, 3, {0xe1,0xb2,0x9b,}},
    {0x10dc, 3, {0xe1,0xb2,0x9c,}},
    {0x10dd, 3, {0xe1,0xb2,0x9d,}},
    {0x10de, 3, {0xe1,0xb2,0x9e,}},
    {0x10df, 3, {0xe1,0xb2,0x9f,}},
    {0x10e0, 3, {0xe1,0xb2,0xa0,}},
    {0x10e1, 3, {0xe1,0xb2,0xa1,}},
    {0x10e2, 3, {0xe1,0xb2,0xa2,}},
    {0x10e3, 3, {0xe1,0xb2,0xa3,}},
    {0x10e4, 3, {0xe1,0xb2,0xa4,}},
    {0x10e5, 3, {0xe1,0xb2,0xa5,}},
    {0x10e6, 3, {0xe1,0xb2,0xa6,}},
    {0x10e7, 3, {0xe1,0xb2,0xa7,}},
    {0x10e8, 3, {0xe1,0xb2,0xa8,}},
    {0x10e9, 3, {0xe1,0xb2,0xa9,}},
    {0x10ea, 3, {0xe1,0xb2,0xaa,}},
    {0x10eb, 3, {0xe1,0xb2,0xab,}},
    {0x10ec, 3, {0xe1,0xb2,0xac,}},
    {0x10ed, 3, {0xe1,0xb2,0xad,}},
    {0x10ee, 3, {0xe1,0xb2,0xae,}},
    {0x10ef, 3, {0xe1,0xb2,0xaf,}},
    {0x10f0, 3, {0xe1,0xb2,0xb0,}},
    {0x10f1, 3, {0xe1,0xb2,0xb1,}},
    {0x10f2, 3, {0xe1,0xb2,0xb2,}},
    {0x10f3, 3, {0xe1,0xb2,0xb3,}},
    {0x10f4, 3, {0xe1,0xb2,0xb4,}},
    {0x10f5, 3, {0xe1,0xb2,0xb5,}},
    {0x10f6, 3, {0xe1,0xb2,0xb6,}},
    {0x10f7, 3, {0xe1,0xb2,0xb7,}},
    {0x10f8, 3, {0xe1,0xb2,0xb8,}},
    {0x10f9, 3, {0xe1,0xb2,0xb9,}},
    {0x10fa, 3, {0xe1,0xb2,0xba,}},
    {0x10fd, 3, {0xe1,0xb2,0xbd,}},
    {0x10fe, 3, {0xe1,0xb2,0xbe,}},
    {0x10ff, 3, {0xe1,0xb2,0xbf,}},
    {0x13f8, 3, {0xe1,0x8f,0xb0,}},
    {0x13f9, 3, {0xe1,0x8f,0xb1,}},
    {0x13fa, 3, {0xe1,0x8f,0xb2,}},
    {0x13fb, 3, {0xe1,0x8f,0xb3,}},
    {0x13fc, 3, {0xe1,0x8f,0xb4,}},
    {0x13fd, 3, {0xe1,0x8f,0xb5,}},
    {0x1c80, 2, {0xd0,0x92,}},
    {0x1c81, 2, {0xd0,0x94,}},
    {0x1c82, 2, {0xd0,0x9e,}},
    {0x1c83, 2, {0xd0,0xa1,}},
    {0x1c84, 2, {0xd0,0xa2,}},
    {0x1c85, 2, {0xd0,0xa2,}},
    {0x1c86, 2, {0xd0,0xaa,}},
    {0x1c87, 2, {0xd1,0xa2,}},
    {0x1c88, 3, {0xea,0x99,0x8a,}},
    {0x1d79, 3, {0xea,0x9d,0xbd,}},
    {0x1d7d, 3, {0xe2,0xb1,0xa3,}},
    {0x1d8e, 3, {0xea,0x9f,0x86,}},
    {0x1e01, 3, {0xe1,0xb8,0x80,}},
    {0x1e03, 3, {0xe1,0xb8,0x82,}},
    {0x1e05, 3, {0xe1,0xb8,0x84,}},
    {0x1e07, 3, {0xe1,0xb8,0x86,}},
    {0x1e09, 3, {0xe1,0xb8,0x88,}},
    {0x1e0b, 3, {0xe1,0xb8,0x8a,}},
    {0x1e0d, 3, {0xe1,0xb8,0x8c,}},
    {0x1e0f, 3, {0xe1,0xb8,0x8e,}},
    {0x1e11, 3, {0xe1,0xb8,0x90,}},
    {0x1e13, 3, {0xe1,0xb8,0x92,}},
    {0x1e15, 3, {0xe1,0xb8,0x94,}},
    {0x1e17, 3, {0xe1,0xb8,0x96,}},
    {0x1e19, 3, {0xe1,0xb8,0x98,}},
    {0x1e1b, 3, {0xe1,0xb8,0x9a,}},
    {0x1e1d, 3, {0xe1,0xb8,0x9c,}},
    {0x1e1f, 3, {0xe1,0xb8,0x9e,}},
    {0x1e21, 3, {0xe1,0xb8,0xa0,}},
    {0x1e23, 3, {0xe1,0xb8,0xa2,}},
    {0x1e25, 3, {0xe1,0xb8,0xa4,}},
    {0x1e27, 3, {0xe1,0xb8,0xa6,}},
    {0x1e29, 3, {0xe1,0xb8,0xa8,}},
    {0x1e2b, 3, {0xe1,0xb8,0xaa,}},
    {0x1e2d, 3, {0xe1,0xb8,0xac,}},
    {0x1e2f, 3, {0xe1,0xb8,0xae,}},
    {0x1e31, 3, {0xe1,0xb8,0xb0,}},
    {0x1e33, 3, {0xe1,0xb8,0xb2,}},
    {0x1e35, 3, {0xe1,0xb8,0xb4,}},
    {0x1e37, 3, {0xe1,0xb8,0xb6,}},
    {0x1e39, 3, {0xe1,0xb8,0xb8,}},
    {0x1e3b, 3, {0xe1,0xb8,0xba,}},
    {0x1e3d, 3, {0xe1,0xb8,0xbc,}},
    {0x1e3f, 3, {0xe1,0xb8,0xbe,}},
    {0x1e41, 3, {0xe1,0xb9,0x80,}},
    {0x1e43, 3, {0xe1,0xb9,0x82,}},
    {0x1e45, 3, {0xe1,0xb9,0x84,}},
    {0x1e47, 3, {0xe1,0xb9,0x86,}},
    {0x1e49, 3, {0xe1,0xb9,0x88,}},
    {0x1e4b, 3, {0xe1,0xb9,0x8a,}},
    {0x1e4d, 3, {0xe1,0xb9,0x8c,}},
    {0x1e4f, 3, {0xe1,0xb9,0x8e,}},
    {0x1e51, 3, {0xe1,0xb9,0x90,}},
    {0x1e53, 3, {0xe1,0xb9,0x92,}},
    {0x1e55, 3, {0xe1,0xb9,0x94,}},
    {0x1e57, 3, {0xe1,0xb9,0x96,}},
    {0x1e59, 3, {0xe1,0xb9,0x98,}},
    {0x1e5b, 3, {0xe1,0xb9,0x9a,}},
    {0x1e5d, 3, {0xe1,0xb9,0x9c,}},
    {0x1e5f, 3, {0xe1,0xb9,0x9e,}},
    {0x1e61, 3, {0xe1,0xb9,0xa0,}},
    {0x1e63, 3, {0xe1,0xb9,0xa2,}},
    {0x1e65, 3, {0xe1,0xb9,0xa4,}},
    {0x1e67, 3, {0xe1,0xb9,0xa6,}},
    {0x1e69, 3, {0xe1,0xb9,0xa8,}},
    {0x1e6b, 3, {0xe1,0xb9,0xaa,}},
    {0x1e6d, 3, {0xe1,0xb9,0xac,}},
    {0x1e6f, 3, {0xe1,0xb9,0xae,}},
    {0x1e71, 3, {0xe1,0xb9,0xb0,}},
    {0x1e73, 3, {0xe1,0xb9,0xb2,}},
    {0x1e75, 3, {0xe1,0xb9,0xb4,}},
    {0x1e77, 3, {0xe1,0xb9,0xb6,}},
    {0x1e79, 3, {0xe1,0xb9,0xb8,}},
    {0x1e7b, 3, {0xe1,0xb9,0xba,}},
    {0x1e7d, 3, {0xe1,0xb9,0xbc,}},
    {0x1e7f, 3, {0xe1,0xb9,0xbe,}},
    {0x1e81, 3, {0xe1,0xba,0x80,}},
    {0x1e83, 3, {0xe1,0xba,0x82,}},
    {0x1e85, 3, {0xe1,0xba,0x84,}},
    {0x1e87, 3, {0xe1,0xba,0x86,}},
    {0x1e89, 3, {0xe1,0xba,0x88,}},
    {0x1e8b, 3, {0xe1,0xba,0x8a,}},
    {0x1e8d, 3, {0xe1,0xba,0x8c,}},
    {0x1e8f, 3, {0xe1,0xba,0x8e,}},
    {0x1e91, 3, {0xe1,0xba,0x90,}},
    {0x1e93, 3, {0xe1,0xba,0x92,}},
    {0x1e95, 3, {0xe1,0xba,0x94,}},
    {0x1e96, 3, {0x48,0xcc,0xb1,}},
    {0x1e97, 3, {0x54,0xcc,0x88,}},
    {0x1e98, 3, {0x57,0xcc,0x8a,}},
    {0x1e99, 3, {0x59,0xcc,0x8a,}},
    {0x1e9a, 3, {0x41,0xca,0xbe,}},
    {0x1e9b, 3, {0xe1,0xb9,0xa0,}},
    {0x1ea1, 3, {0xe1,0xba,0xa0,}},
    {0x1ea3, 3, {0xe1,0xba,0xa2,}},
    {0x1ea5, 3, {0xe1,0xba,0xa4,}},
    {0x1ea7, 3, {0xe1,0xba,0xa6,}},
    {0x1ea9, 3, {0xe1,0xba,0xa8,}},
    {0x1eab, 3, {0xe1,0xba,0xaa,}},
    {0x1ead, 3, {0xe1,0xba,0xac,}},
    {0x1eaf, 3, {0xe1,0xba,0xae,}},
    {0x1eb1, 3, {0xe1,0xba,0xb0,}},
    {0x1eb3, 3, {0xe1,0xba,0xb2,}},
    {0x1eb5, 3, {0xe1,0xba,0xb4,}},
    {0x1eb7, 3, {0xe1,0xba,0xb6,}},
    {0x1eb9, 3, {0xe1,0xba,0xb8,}},
    {0x1ebb, 3, {0xe1,0xba,0xba,}},
    {0x1ebd, 3, {0xe1,0xba,0xbc,}},
    {0x1ebf, 3, {0xe1,0xba,0xbe,}},
    {0x1ec1, 3, {0xe1,0xbb,0x80,}},
    {0x1ec3, 3, {0xe1,0xbb,0x82,}},
    {0x1ec5, 3, {0xe1,0xbb,0x84,}},
    {0x1ec7, 3, {0xe1,0xbb,0x86,}},
    {0x1ec9, 3, {0xe1,0xbb,0x88,}},
    {0x1ecb, 3, {0xe1,0xbb,0x8a,}},
    {0x1ecd, 3, {0xe1,0xbb,0x8c,}},
    {0x1ecf, 3, {0xe1,0xbb,0x8e,}},
    {0x1ed1, 3, {0xe1,0xbb,0x90,}},
    {0x1ed3, 3, {0xe1,0xbb,0x92,}},
    {0x1ed5, 3, {0xe1,0xbb,0x94,}},
    {0x1ed7, 3, {0xe1,0xbb,0x96,}},
    {0x1ed9, 3, {0xe1,0xbb,0x98,}},
    {0x1edb, 3, {0xe1,0xbb,0x9a,}},
    {0x1edd, 3, {0xe1,0xbb,0x9c,}},
    {0x1edf, 3, {0xe1,0xbb,0x9e,}},
    {0x1ee1, 3, {0xe1,0xbb,0xa0,}},
    {0x1ee3, 3, {0xe1,0xbb,0xa2,}},
    {0x1ee5, 3, {0xe1,0xbb,0xa4,}},
    {0x1ee7, 3, {0xe1,0xbb,0xa6,}},
    {0x1ee9, 3, {0xe1,0xbb,0xa8,}},
    {0x1eeb, 3, {0xe1,0xbb,0xaa,}},
    {0x1eed, 3, {0xe1,0xbb,0xac,}},
    {0x1eef, 3, {0xe1,0xbb,0xae,}},
    {0x1ef1, 3, {0xe1,0xbb,0xb0,}},
    {0x1ef3, 3, {0xe1,0xbb,0xb2,}},
    {0x1ef5, 3, {0xe1,0xbb,0xb4,}},
    {0x1ef7, 3, {0xe1,0xbb,0xb6,}},
    {0x1ef9, 3, {0xe1,0xbb,0xb8,}},
    {0x1efb, 3, {0xe1,0xbb,0xba,}},
    {0x1efd, 3, {0xe1,0xbb,0xbc,}},
    {0x1eff, 3, {0xe1,0xbb,0xbe,}},
    {0x1f00, 3, {0xe1,0xbc,0x88,}},
    {0x1f01, 3, {0xe1,0xbc,0x89,}},
    {0x1f02, 3, {0xe1,0xbc,0x8a,}},
    {0x1f03, 3, {0xe1,0xbc,0x8b,}},
    {0x1f04, 3, {0xe1,0xbc,0x8c,}},
    {0x1f05, 3, {0xe1,0xbc,0x8d,}},
    {0x1f06, 3, {0xe1,0xbc,0x8e,}},
    {0x1f07, 3, {0xe1,0xbc,0x8f,}},
    {0x1f10, 3, {0xe1,0xbc,0x98,}},
    {0x1f11, 3, {0xe1,0xbc,0x99,}},
    {0x1f12, 3, {0xe1,0xbc,0x9a,}},
    {0x1f13, 3, {0xe1,0xbc,0x9b,}},
    {0x1f14, 3, {0xe1,0xbc,0x9c,}},
    {0x1f15, 3, {0xe1,0xbc,0x9d,}},
    {0x1f20, 3, {0xe1,0xbc,0xa8,}},
    {0x1f21, 3, {0xe1,0xbc,0xa9,}},
    {0x1f22, 3, {0xe1,0xbc,0xaa,}},
    {0x1f23, 3, {0xe1,0xbc,0xab,}},
    {0x1f24, 3, {0xe1,0xbc,0xac,}},
    {0x1f25, 3, {0xe1,0xbc,0xad,}},
    {0x1f26, 3, {0xe1,0xbc,0xae,}},
    {0x1f27, 3, {0xe1,0xbc,0xaf,}},
    {0x1f30, 3, {0xe1,0xbc,0xb8,}},
    {0x1f31, 3, {0xe1,0xbc,0xb9,}},
    {0x1f32, 3, {0xe1,0xbc,0xba,}},
    {0x1f33, 3, {0xe1,0xbc,0xbb,}},
    {0x1f34, 3, {0xe1,0xbc,0xbc,}},
    {0x1f35, 3, {0xe1,0xbc,0xbd,}},
    {0x1f36, 3, {0xe1,0xbc,0xbe,}},
    {0x1f37, 3, {0xe1,0xbc,0xbf,}},
    {0x1f40, 3, {0xe1,0xbd,0x88,}},
    {0x1f41, 3, {0xe1,0xbd,0x89,}},
    {0x1f42, 3, {0xe1,0xbd,0x8a,}},
    {0x1f43, 3, {0xe1,0xbd,0x8b,}},
    {0x1f44, 3, {0xe1,0xbd,0x8c,}},
    {0x1f45, 3, {0xe1,0xbd,0x8d,}},
    {0x1f50, 4, {0xce,0xa5,0xcc,0x93,}},
    {0x1f51, 3, {0xe1,0xbd,0x99,}},
    {0x1f52, 6, {0xce,0xa5,0xcc,0x93,0xcc,0x80,}},
    {0x1f53, 3, {0xe1,0xbd,0x9b,}},
    {0x1f54, 6, {0xce,0xa5,0xcc,0x93,0xcc,0x81,}},
    {0x1f55, 3, {0xe1,0xbd,0x9d,}},
    {0x1f56, 6, {0xce,0xa5,0xcc,0x93,0xcd,0x82,}},
    {0x1f57, 3, {0xe1,0xbd,0x9f,}},
    {0x1f60, 3, {0xe1,0xbd,0xa8,}},
    {0x1f61, 3, {0xe1,0xbd,0xa9,}},
    {0x1f62, 3, {0xe1,0xbd,0xaa,}},
    {0x1f63, 3, {0xe1,0xbd,0xab,}},
    {0x1f64, 3, {0xe1,0xbd,0xac,}},
    {0x1f65, 3, {0xe1,0xbd,0xad,}},
    {0x1f66, 3, {0xe1,0xbd,0xae,}},
    {0x1f67, 3, {0xe1,0xbd,0xaf,}},
    {0x1f70, 3, {0xe1,0xbe,0xba,}},
    {0x1f71, 3, {0xe1,0xbe,0xbb,}},
    {0x1f72, 3, {0xe1,0xbf,0x88,}},
    {0x1f73, 3, {0xe1,0xbf,0x89,}},
    {0x1f74, 3, {0xe1,0xbf,0x8a,}},
    {0x1f75, 3, {0xe1,0xbf,0x8b,}},
    {0x1f76, 3, {0xe1,0xbf,0x9a,}},
    {0x1f77, 3, {0xe1,0xbf,0x9b,}},
    {0x1f78, 3, {0xe1,0xbf,0xb8,}},
    {0x1f79, 3, {0xe1,0xbf,0xb9,}},
    {0x1f7a, 3, {0xe1,0xbf,0xaa,}},
    {0x1f7b, 3, {0xe1,0xbf,0xab,}},
    {0x1f7c, 3, {0xe1,0xbf,0xba,}},
    {0x1f7d, 3, {0xe1,0xbf,0xbb,}},
    {0x1f80, 5, {0xe1,0xbc,0x88,0xce,0x99,}},
    {0x1f81, 5, {0xe1,0xbc,0x89,0xce,0x99,}},
    {0x1f82, 5, {0xe1,0xbc,0x8a,0xce,0x99,}},
    {0x1f83, 5, {0xe1,0xbc,0x8b,0xce,0x99,}},
    {0x1f84, 5, {0xe1,0xbc,0x8c,0xce,0x99,}},
    {0x1f85, 5, {0xe1,0xbc,0x8d,0xce,0x99,}},
    {0x1f86, 5, {0xe1,0xbc,0x8e,0xce,0x99,}},
    {0x1f87, 5, {0xe1,0xbc,0x8f,0xce,0x99,}},
    {0x1f88, 5, {0xe1,0xbc,0x88,0xce,0x99,}},
    {0x1f89, 5, {0xe1,0xbc,0x89,0xce,0x99,}},
    {0x1f8a, 5, {0xe1,0xbc,0x8a,0xce,0x99,}},
    {0x1f8b, 5, {0xe1,0xbc,0x8b,0xce,0x99,}},
    {0x1f8c, 5, {0xe1,0xbc,0x8c,0xce,0x99,}},
    {0x1f8d, 5, {0xe1,0xbc,0x8d,0xce,0x99,}},
    {0x1f8e, 5, {0xe1,0xbc,0x8e,0xce,0x99,}},
    {0x1f8f, 5, {0xe1,0xbc,0x8f,0xce,0x99,}},
    {0x1f90, 5, {0xe1,0xbc,0xa8,0xce,0x99,}},
    {0x1f91, 5, {0xe1,0xbc,0xa9,0xce,0x99,}},
    {0x1f92, 5, {0xe1,0xbc,0xaa,0xce,0x99,}},
    {0x1f93, 5, {0xe1,0xbc,0xab,0xce,0x99,}},
    {0x1f94, 5, {0xe1,0xbc,0xac,0xce,0x99,}},
    {0x1f95, 5, {0xe1,0xbc,0xad,0xce,0x99,}},
    {0x1f96, 5, {0xe1,0xbc,0xae,0xce,0x99,}},
    {0x1f97, 5, {0xe1,0xbc,0xaf,0xce,0x99,}},
    {0x1f98, 5, {0xe1,0xbc,0xa8,0xce,0x99,}},
    {0x1f99, 5, {0xe1,0xbc,0xa9,0xce,0x99,}},
    {0x1f9a, 5, {0xe1,0xbc,0xaa,0xce,0x99,}},
    {0x1f9b, 5, {0xe1,0xbc,0xab,0xce,0x99,}},
    {0x1f9c, 5, {0xe1,0xbc,0xac,0xce,0x99,}},
    {0x1f9d, 5, {0xe1,0xbc,0xad,0xce,0x99,}},
    {0x1f9e, 5, {0xe1,0xbc,0xae,0xce,0x99,}},
    {0x1f9f, 5, {0xe1,0xbc,0xaf,0xce,0x99,}},
    {0x1fa0, 5, {0xe1,0xbd,0xa8,0xce,0x99,}},
    {0x1fa1, 5, {0xe1,0xbd,0xa9,0xce,0x99,}},
    {0x1fa2, 5, {0xe1,0xbd,0xaa,0xce,0x99,}},
    {0x1fa3, 5, {0xe1,0xbd,0xab,0xce,0x99,}},
    {0x1fa4, 5, {0xe1,0xbd,0xac,0xce,0x99,}},
    {0x1fa5, 5, {0xe1,0xbd,0xad,0xce,0x99,}},
    {0x1fa6, 5, {0xe1,0xbd,0xae,0xce,0x99,}},
    {0x1fa7, 5, {0xe1,0xbd,0xaf,0xce,0x99,}},
    {0x1fa8, 5, {0xe1,0xbd,0xa8,0xce,0x99,}},
    {0x1fa9, 5, {0xe1,0xbd,0xa9,0xce,0x99,}},
    {0x1faa, 5, {0xe1,0xbd,0xaa,0xce,0x99,}},
    {0x1fab, 5, {0xe1,0xbd,0xab,0xce,0x99,}},
    {0x1fac, 5, {0xe1,0xbd,0xac,0xce,0x99,}},
    {0x1fad, 5, {0xe1,0xbd,0xad,0xce,0x99,}},
    {0x1fae, 5, {0xe1,0xbd,0xae,0xce,0x99,}},
    {0x1faf, 5, {0xe1,0xbd,0xaf,0xce,0x99,}},
    {0x1fb0, 3, {0xe1,0xbe,0xb8,}},
    {0x1fb1, 3, {0xe1,0xbe,0xb9,}},
    {0x1fb2, 5, {0xe1,0xbe,0xba,0xce,0x99,}},
    {0x1fb3, 4, {0xce,0x91,0xce,0x99,}},
    {0x1fb4, 4, {0xce,0x86,0xce,0x99,}},
    {0x1fb6, 4, {0xce,0x91,0xcd,0x82,}},
    {0x1fb7, 6, {0xce,0x91,0xcd,0x82,0xce,0x99,}},
    {0x1fbc, 4, {0xce,0x91,0xce,0x99,}},
    {0x1fbe, 2, {0xce,0x99,}},
    {0x1fc2, 5, {0xe1,0xbf,0x8a,0xce,0x99,}},
    {0x1fc3, 4, {0xce,0x97,0xce,0x99,}},
    {0x1fc4, 4, {0xce,0x89,0xce,0x99,}},
    {0x1fc6, 4, {0xce,0x97,0xcd,0x82,}},
    {0x1fc7, 6, {0xce,0x97,0xcd,0x82,0xce,0x99,}},
    {0x1fcc, 4, {0xce,0x97,0xce,0x99,}},
    {0x1fd0, 3, {0xe1,0xbf,0x98,}},
    {0x1fd1, 3, {0xe1,0xbf,0x99,}},
    {0x1fd2, 6, {0xce,0x99,0xcc,0x88,0xcc,0x80,}},
    {0x1fd3, 6, {0xce,0x99,0xcc,0x88,0xcc,0x81,}},
    {0x1fd6, 4, {0xce,0x99,0xcd,0x82,}},
    {0x1fd7, 6, {0xce,0x99,0xcc,0x88,0xcd,0x82,}},
    {0x1fe0, 3, {0xe1,0xbf,0xa8,}},
    {0x1fe1, 3, {0xe1,0xbf,0xa9,}},
    {0x1fe2, 6, {0xce,0xa5,0xcc,0x88,0xcc,0x80,}},
    {0x1fe3, 6, {0xce,0xa5,0xcc,0x88,0xcc,0x81,}},
    {0x1fe4, 4, {0xce,0xa1,0xcc,0x93,}},
    {0x1fe5, 3, {0xe1,0xbf,0xac,}},
    {0x1fe6, 4, {0xce,0xa5,0xcd,0x82,}},
    {0x1fe7, 6, {0xce,0xa5,0xcc,0x88,0xcd,0x82,}},
    {0x1ff2, 5, {0xe1,0xbf,0xba,0xce,0x99,}},
    {0x1ff3, 4, {0xce,0xa9,0xce,0x99,}},
    {0x1ff4, 4, {0xce,0x8f,0xce,0x99,}},
    {0x1ff6, 4, {0xce,0xa9,0xcd,0x82,}},
    {0x1ff7, 6, {0xce,0xa9,0xcd,0x82,0xce,0x99,}},
    {0x1ffc, 4, {0xce,0xa9,0xce,0x99,}},
    {0x214e, 3, {0xe2,0x84,0xb2,}},
    {0x2170, 3, {0xe2,0x85,0xa0,}},
    {0x2171, 3, {0xe2,0x85,0xa1,}},
    {0x2172, 3, {0xe2,0x85,0xa2,}},
    {0x2173, 3, {0xe2,0x85,0xa3,}},
    {0x2174, 3, {0xe2,0x85,0xa4,}},
    {0x2175, 3, {0xe2,0x85,0xa5,}},
    {0x2176, 3, {0xe2,0x85,0xa6,}},
    {0x2177, 3, {0xe2,0x85,0xa7,}},
    {0x2178, 3, {0xe2,0x85,0xa8,}},
    {0x2179, 3, {0xe2,0x85,0xa9,}},
    {0x217a, 3, {0xe2,0x85,0xaa,}},
    {0x217b, 3, {0xe2,0x85,0xab,}},
    {0x217c, 3, {0xe2,0x85,0xac,}},
    {0x217d, 3, {0xe2,0x85,0xad,}},
    {0x217e, 3, {0xe2,0x85,0xae,}},
    {0x217f, 3, {0xe2,0x85,0xaf,}},
    {0x2184, 3, {0xe2,0x86,0x83,}},
    {0x24d0, 3, {0xe2,0x92,0xb6,}},
    {0x24d1, 3, {0xe2,0x92,0xb7,}},
    {0x24d2, 3, {0xe2,0x92,0xb8,}},
    {0x24d3, 3, {0xe2,0x92,0xb9,}},
    {0x24d4, 3, {0xe2,0x92,0xba,}},
    {0x24d5, 3, {0xe2,0x92,0xbb,}},
    {0x24d6, 3, {0xe2,0x92,0xbc,}},
    {0x24d7, 3, {0xe2,0x92,0xbd,}},
    {0x24d8, 3, {0xe2,0x92,0xbe,}},
    {0x24d9, 3, {0xe2,0x92,0xbf,}},
    {0x24da, 3, {0xe2,0x93,0x80,}},
    {0x24db, 3, {0xe2,0x93,0x81,}},
    {0x24dc, 3, {0xe2,0x93,0x82,}},
    {0x24dd, 3, {0xe2,0x93,0x83,}},
    {0x24de, 3, {0xe2,0x93,0x84,}},
    {0x24df, 3, {0xe2,0x93,0x85,}},
    {0x24e0, 3, {0xe2,0x93,0x86,}},
    {0x24e1, 3, {0xe2,0x93,0x87,}},
    {0x24e2, 3, {0xe2,0x93,0x88,}},
    {0x24e3, 3, {0xe2,0x93,0x89,}},
    {0x24e4, 3, {0xe2,0x93,0x8a,}},
    {0x24e5, 3, {0xe2,0x93,0x8b,}},
    {0x24e6, 3, {0xe2,0x93,0x8c,}},
    {0x24e7, 3, {0xe2,0x93,0x8d,}},
    {0x24e8, 3, {0xe2,0x93,0x8e,}},
    {0x24e9, 3, {0xe2,0x93,0x8f,}},
    {0x2c30, 3, {0xe2,0xb0,0x80,}},
    {0x2c31, 3, {0xe2,0xb0,0x81,}},
    {0x2c32, 3, {0xe2,0xb0,0x82,}},
    {0x2c33, 3, {0xe2,0xb0,0x83,}},
    {0x2c34, 3, {0xe2,0xb0,0x84,}},
    {0x2c35, 3, {0xe2,0xb0,0x85,}},
    {0x2c36, 3, {0xe2,0xb0,0x86,}},
    {0x2c37, 3, {0xe2,0xb0,0x87,}},
    {0x2c38, 3, {0xe2,0xb0,0x88,}},
    {0x2c39, 3, {0xe2,0xb0,0x89,}},
    {0x2c3a, 3, {0xe2,0xb0,0x8a,}},
    {0x2c3b, 3, {0xe2,0xb0,0x8b,}},
    {0x2c3c, 3, {0xe2,0xb0,0x8c,}},
    {0x2c3d, 3, {0xe2,0xb0,0x8d,}},
    {0x2c3e, 3, {0xe2,0xb0,0x8e,}},
    {0x2c3f, 3, {0xe2,0xb0,0x8f,}},
    {0x2c40, 3, {0xe2,0xb0,0x90,}},
    {0x2c41, 3, {0xe2,0xb0,0x91,}},
    {0x2c42, 3, {0xe2,0xb0,0x92,}},
    {0x2c43, 3, {0xe2,0xb0,0x93,}},
    {0x2c44, 3, {0xe2,0xb0,0x94,}},
    {0x2c45, 3, {0xe2,0xb0,0x95,}},
    {0x2c46, 3, {0xe2,0xb0,0x96,}},
    {0x2c47, 3, {0xe2,0xb0,0x97,}},
    {0x2c48, 3, {0xe2,0xb0,0x98,}},
    {0x2c49, 3, {0xe2,0xb0,0x99,}},
    {0x2c4a, 3, {0xe2,0xb0,0x9a,}},
    {0x2c4b, 3, {0xe2,0xb0,0x9b,}},
    {0x2c4c, 3, {0xe2,0xb0,0x9c,}},
    {0x2c4d, 3, {0xe2,0xb0,0x9d,}},
    {0x2c4e, 3, {0xe2,0xb0,0x9e,}},
    {0x2c4f, 3, {0xe2,0xb0,0x9f,}},
    {0x2c50, 3, {0xe2,0xb0,0xa0,}},
    {0x2c51, 3, {0xe2,0xb0,0xa1,}},
    {0x2c52, 3, {0xe2,0xb0,0xa2,}},
    {0x2c53, 3, {0xe2,0xb0,0xa3,}},
    {0x2c54, 3, {0xe2,0xb0,0xa4,}},
    {0x2c55, 3, {0xe2,0xb0,0xa5,}},
    {0x2c56, 3, {0xe2,0xb0,0xa6,}},
    {0x2c57, 3, {0xe2,0xb0,0xa7,}},
    {0x2c58, 3, {0xe2,0xb0,0xa8,}},
    {0x2c59, 3, {0xe2,0xb0,0xa9,}},
    {0x2c5a, 3, {0xe2,0xb0,0xaa,}},
    {0x2c5b, 3, {0xe2,0xb0,0xab,}},
    {0x2c5c, 3, {0xe2,0xb0,0xac,}},
    {0x2c5d, 3, {0xe2,0xb0,0xad,}},
    {0x2c5e, 3, {0xe2,0xb0,0xae,}},
    {0x2c5f, 3, {0xe2,0xb0,0xaf,}},
    {0x2c61, 3, {0xe2,0xb1,0xa0,}},
    {0x2c65, 2, {0xc8,0xba,}},
    {0x2c66, 2, {0xc8,0xbe,}},
    {0x2c68, 3, {0xe2,0xb1,0xa7,}},
    {0x2c6a, 3, {0xe2,0xb1,0xa9,}},
    {0x2c6c, 3, {0xe2,0xb1,0xab,}},
    {0x2c73, 3, {0xe2,0xb1,0xb2,}},
    {0x2c76, 3, {0xe2,0xb1,0xb5,}},
    {0x2c81, 3, {0xe2,0xb2,0x80,}},
    {0x2c83, 3, {0xe2,0xb2,0x82,}},
    {0x2c85, 3, {0xe2,0xb2,0x84,}},
    {0x2c87, 3, {0xe2,0xb2,0x86,}},
    {0x2c89, 3, {0xe2,0xb2,0x88,}},
    {0x2c8b, 3, {0xe2,0xb2,0x8a,}},
    {0x2c8d, 3, {0xe2,0xb2,0x8c,}},
    {0x2c8f, 3, {0xe2,0xb2,0x8e,}},
    {0x2c91, 3, {0xe2,0xb2,0x90,}},
    {0x2c93, 3, {0xe2,0xb2,0x92,}},
    {0x2c95, 3, {0xe2,0xb2,0x94,}},
    {0x2c97, 3, {0xe2,0xb2,0x96,}},
    {0x2c99, 3, {0xe2,0xb2,0x98,}},
    {0x2c9b, 3, {0xe2,0xb2,0x9a,}},
    {0x2c9d, 3, {0xe2,0xb2,0x9c,}},
    {0x2c9f, 3, {0xe2,0xb2,0x9e,}},
    {0x2ca1, 3, {0xe2,0xb2,0xa0,}},
    {0x2ca3, 3, {0xe2,0xb2,0xa2,}},
    {0x2ca5, 3, {0xe2,0xb2,0xa4,}},
    {0x2ca7, 3, {0xe2,0xb2,0xa6,}},
    {0x2ca9, 3, {0xe2,0xb2,0xa8,}},
    {0x2cab, 3, {0xe2,0xb2,0xaa,}},
    {0x2cad, 3, {0xe2,0xb2,0xac,}},
    {0x2caf, 3, {0xe2,0xb2,0xae,}},
    {0x2cb1, 3, {0xe2,0xb2,0xb0,}},
    {0x2cb3, 3, {0xe2,0xb2,0xb2,}},
    {0x2cb5, 3, {0xe2,0xb2,0xb4,}},
    {0x2cb7, 3, {0xe2,0xb2,0xb6,}},
    {0x2cb9, 3, {0xe2,0xb2,0xb8,}},
    {0x2cbb, 3, {0xe2,0xb2,0xba,}},
    {0x2cbd, 3, {0xe2,0xb2,0xbc,}},
    {0x2cbf, 3, {0xe2,0xb2,0xbe,}},
    {0x2cc1, 3, {0xe2,0xb3,0x80,}},
    {0x2cc3, 3, {0xe2,0xb3,0x82,}},
    {0x2cc5, 3, {0xe2,0xb3,0x84,}},
    {0x2cc7, 3, {0xe2,0xb3,0x86,}},
    {0x2cc9, 3, {0xe2,0xb3,0x88,}},
    {0x2ccb, 3, {0xe2,0xb3,0x8a,}},
    {0x2ccd, 3, {0xe2,0xb3,0x8c,}},
    {0x2ccf, 3, {0xe2,0xb3,0x8e,}},
    {0x2cd1, 3, {0xe2,0xb3,0x90,}},
    {0x2cd3, 3, {0xe2,0xb3,0x92,}},
    {0x2cd5, 3, {0xe2,0xb3,0x94,}},
    {0x2cd7, 3, {0xe2,0xb3,0x96,}},
    {0x2cd9, 3, {0xe2,0xb3,0x98,}},
    {0x2cdb, 3, {0xe2,0xb3,0x9a,}},
    {0x2cdd, 3, {0xe2,0xb3,0x9c,}},
    {0x2cdf, 3, {0xe2,0xb3,0x9e,}},
    {0x2ce1, 3, {0xe2,0xb3,0xa0,}},
    {0x2ce3, 3, {0xe2,0xb3,0xa2,}},
    {0x2cec, 3, {0xe2,0xb3,0xab,}},
    {0x2cee, 3, {0xe2,0xb3,0xad,}},
    {0x2cf3, 3, {0xe2,0xb3,0xb2,}},
    {0x2d00, 3, {0xe1,0x82,0xa0,}},
    {0x2d01, 3, {0xe1,0x82,0xa1,}},
    {0x2d02, 3, {0xe1,0x82,0xa2,}},
    {0x2d03, 3, {0xe1,0x82,0xa3,}},
    {0x2d04, 3, {0xe1,0x82,0xa4,}},
    {0x2d05, 3, {0xe1,0x82,0xa5,}},
    {0x2d06, 3, {0xe1,0x82,0xa6,}},
    {0x2d07, 3, {0xe1,0x82,0xa7,}},
    {0x2d08, 3, {0xe1,0x82,0xa8,}},
    {0x2d09, 3, {0xe1,0x82,0xa9,}},
    {0x2d0a, 3, {0xe1,0x82,0xaa,}},
    {0x2d0b, 3, {0xe1,0x82,0xab,}},
    {0x2d0c, 3, {0xe1,0x82,0xac,}},
    {0x2d0d, 3, {0xe1,0x82,0xad,}},
    {0x2d0e, 3, {0xe1,0x82,0xae,}},
    {0x2d0f, 3, {0xe1,0x82,0xaf,}},
    {0x2d10, 3, {0xe1,0x82,0xb0,}},
    {0x2d11, 3, {0xe1,0x82,0xb1,}},
    {0x2d12, 3, {0xe1,0x82,0xb2,}},
    {0x2d13, 3, {0xe1,0x82,0xb3,}},
    {0x2d14, 3, {0xe1,0x82,0xb4,}},
    {0x2d15, 3, {0xe1,0x82,0xb5,}},
    {0x2d16, 3, {0xe1,0x82,0xb6,}},
    {0x2d17, 3, {0xe1,0x82,0xb7,}},
    {0x2d18, 3, {0xe1,0x82,0xb8,}},
    {0x2d19, 3, {0xe1,0x82,0xb9,}},
    {0x2d1a, 3, {0xe1,0x82,0xba,}},
    {0x2d1b, 3, {0xe1,0x82,0xbb,}},
    {0x2d1c, 3, {0xe1,0x82,0xbc,}},
    {0x2d1d, 3, {0xe1,0x82,0xbd,}},
    {0x2d1e, 3, {0xe1,0x82,0xbe,}},
    {0x2d1f, 3, {0xe1,0x82,0xbf,}},
    {0x2d20, 3, {0xe1,0x83,0x80,}},
    {0x2d21, 3, {0xe1,0x83,0x81,}},
    {0x2d22, 3, {0xe1,0x83,0x82,}},
    {0x2d23, 3, {0xe1,0x83,0x83,}},
    {0x2d24, 3, {0xe1,0x83,0x84,}},
    {0x2d25, 3, {0xe1,0x83,0x85,}},
    {0x2d27, 3, {0xe1,0x83,0x87,}},
    {0x2d2d, 3, {0xe1,0x83,0x8d,}},
    {0xa641, 3, {0xea,0x99,0x80,}},
    {0xa643, 3, {0xea,0x99,0x82,}},
    {0xa645, 3, {0xea,0x99,0x84,}},
    {0xa647, 3, {0xea,0x99,0x86,}},
    {0xa649, 3, {0xea,0x99,0x88,}},
    {0xa64b, 3, {0xea,0x99,0x8a,}},
    {0xa64d, 3, {0xea,0x99,0x8c,}},
    {0xa64f, 3, {0xea,0x99,0x8e,}},
    {0xa651, 3, {0xea,0x99,0x90,}},
    {0xa653, 3, {0xea,0x99,0x92,}},
    {0xa655, 3, {0xea,0x99,0x94,}},
    {0xa657, 3, {0xea,0x99,0x96,}},
    {0xa659, 3, {0xea,0x99,0x98,}},
    {0xa65b, 3, {0xea,0x99,0x9a,}},
    {0xa65d, 3, {0xea,0x99,0x9c,}},
    {0xa65f, 3, {0xea,0x99,0x9e,}},
    {0xa661, 3, {0xea,0x99,0xa0,}},
    {0xa663, 3, {0xea,0x99,0xa2,}},
    {0xa665, 3, {0xea,0x99,0xa4,}},
    {0xa667, 3, {0xea,0x99,0xa6,}},
    {0xa669, 3, {0xea,0x99,0xa8,}},
    {0xa66b, 3, {0xea,0x99,0xaa,}},
    {0xa66d, 3, {0xea,0x99,0xac,}},
    {0xa681, 3, {0xea,0x9a,0x80,}},
    {0xa683, 3, {0xea,0x9a,0x82,}},
    {0xa685, 3, {0xea,0x9a,0x84,}},
    {0xa687, 3, {0xea,0x9a,0x86,}},
    {0xa689, 3, {0xea,0x9a,0x88,}},
    {0xa68b, 3, {0xea,0x9a,0x8a,}},
    {0xa68d, 3, {0xea,0x9a,0x8c,}},
    {0xa68f, 3, {0xea,0x9a,0x8e,}},
    {0xa691, 3, {0xea,0x9a,0x90,}},
    {0xa693, 3, {0xea,0x9a,0x92,}},
    {0xa695, 3, {0xea,0x9a,0x94,}},
    {0xa697, 3, {0xea,0x9a,0x96,}},
    {0xa699, 3, {0xea,0x9a,0x98,}},
    {0xa69b, 3, {0xea,0x9a,0x9a,}},
    {0xa723, 3, {0xea,0x9c,0xa2,}},
    {0xa725, 3, {0xea,0x9c,0xa4,}},
    {0xa727, 3, {0xea,0x9c,0xa6,}},
    {0xa729, 3, {0xea,0x9c,0xa8,}},
    {0xa72b, 3, {0xea,0x9c,0xaa,}},
    {0xa72d, 3, {0xea,0x9c,0xac,}},
    {0xa72f, 3, {0xea,0x9c,0xae,}},
    {0xa733, 3, {0xea,0x9c,0xb2,}},
    {0xa735, 3, {0xea,0x9c,0xb4,}},
    {0xa737, 3, {0xea,0x9c,0xb6,}},
    {0xa739, 3, {0xea,0x9c,0xb8,}},
    {0xa73b, 3, {0xea,0x9c,0xba,}},
    {0xa73d, 3, {0xea,0x9c,0xbc,}},
    {0xa73f, 3, {0xea,0x9c,0xbe,}},
    {0xa741, 3, {0xea,0x9d,0x80,}},
    {0xa743, 3, {0xea,0x9d,0x82,}},
    {0xa745, 3, {0xea,0x9d,0x84,}},
    {0xa747, 3, {0xea,0x9d,0x86,}},
    {0xa749, 3, {0xea,0x9d,0x88,}},
    {0xa74b, 3, {0xea,0x9d,0x8a,}},
    {0xa74d, 3, {0xea,0x9d,0x8c,}},
    {0xa74f, 3, {0xea,0x9d,0x8e,}},
    {0xa751, 3, {0xea,0x9d,0x90,}},
    {0xa753, 3, {0xea,0x9d,0x92,}},
    {0xa755, 3, {0xea,0x9d,0x94,}},
    {0xa757, 3, {0xea,0x9d,0x96,}},
    {0xa759, 3, {0xea,0x9d,0x98,}},
    {0xa75b, 3, {0xea,0x9d,0x9a,}},
    {0xa75d, 3, {0xea,0x9d,0x9c,}},
    {0xa75f, 3, {0xea,0x9d,0x9e,}},
    {0xa761, 3, {0xea,0x9d,0xa0,}},
    {0xa763, 3, {0xea,0x9d,0xa2,}},
    {0xa765, 3, {0xea,0x9d,0xa4,}},
    {0xa767, 3, {0xea,0x9d,0xa6,}},
    {0xa769, 3, {0xea,0x9d,0xa8,}},
    {0xa76b, 3, {0xea,0x9d,0xaa,}},
    {0xa76d, 3, {0xea,0x9d,0xac,}},
    {0xa76f, 3, {0xea,0x9d,0xae,}},
    {0xa77a, 3, {0xea,0x9d,0xb9,}},
    {0xa77c, 3, {0xea,0x9d,0xbb,}},
    {0xa77f, 3, {0xea,0x9d,0xbe,}},
    {0xa781, 3, {0xea,0x9e,0x80,}},
    {0xa783, 3, {0xea,0x9e,0x82,}},
    {0xa785, 3, {0xea,0x9e,0x84,}},
    {0xa787, 3, {0xea,0x9e,0x86,}},
    {0xa78c, 3, {0xea,0x9e,0x8b,}},
    {0xa791, 3, {0xea,0x9e,0x90,}},
    {0xa793, 3, {0xea,0x9e,0x92,}},
    {0xa794, 3, {0xea,0x9f,0x84,}},
    {0xa797, 3, {0xea,0x9e,0x96,}},
    {0xa799, 3, {0xea,0x9e,0x98,}},
    {0xa79b, 3, {0xea,0x9e,0x9a,}},
    {0xa79d, 3, {0xea,0x9e,0x9c,}},
    {0xa79f, 3, {0xea,0x9e,0x9e,}},
    {0xa7a1, 3, {0xea,0x9e,0xa0,}},
    {0xa7a3, 3, {0xea,0x9e,0xa2,}},
    {0xa7a5, 3, {0xea,0x9e,0xa4,}},
    {0xa7a7, 3, {0xea,0x9e,0xa6,}},
    {0xa7a9, 3, {0xea,0x9e,0xa8,}},
    {0xa7b5, 3, {0xea,0x9e,0xb4,}},
    {0xa7b7, 3, {0xea,0x9e,0xb6,}},
    {0xa7b9, 3, {0xea,0x9e,0xb8,}},
    {0xa7bb, 3, {0xea,0x9e,0xba,}},
    {0xa7bd, 3, {0xea,0x9e,0xbc,}},
    {0xa7bf, 3, {0xea,0x9e,0xbe,}},
    {0xa7c1, 3, {0xea,0x9f,0x80,}},
    {0xa7c3, 3, {0xea,0x9f,0x82,}},
    {0xa7c8, 3, {0xea,0x9f,0x87,}},
    {0xa7ca, 3, {0xea,0x9f,0x89,}},
    {0xa7d1, 3, {0xea,0x9f,0x90,}},
    {0xa7d7, 3, {0xea,0x9f,0x96,}},
    {0xa7d9, 3, {0xea,0x9f,0x98,}},
    {0xa7f6, 3, {0xea,0x9f,0xb5,}},
    {0xab53, 3, {0xea,0x9e,0xb3,}},
    {0xab70, 3, {0xe1,0x8e,0xa0,}},
    {0xab71, 3, {0xe1,0x8e,0xa1,}},
    {0xab72, 3, {0xe1,0x8e,0xa2,}},
    {0xab73, 3, {0xe1,0x8e,0xa3,}},
    {0xab74, 3, {0xe1,0x8e,0xa4,}},
    {0xab75, 3, {0xe1,0x8e,0xa5,}},
    {0xab76, 3, {0xe1,0x8e,0xa6,}},
    {0xab77, 3, {0xe1,0x8e,0xa7,}},
    {0xab78, 3, {0xe1,0x8e,0xa8,}},
    {0xab79, 3, {0xe1,0x8e,0xa9,}},
    {0xab7a, 3, {0xe1,0x8e,0xaa,}},
    {0xab7b, 3, {0xe1,0x8e,0xab,}},
    {0xab7c, 3, {0xe1,0x8e,0xac,}},
    {0xab7d, 3, {0xe1,0x8e,0xad,}},
    {0xab7e, 3, {0xe1,0x8e,0xae,}},
    {0xab7f, 3, {0xe1,0x8e,0xaf,}},
    {0xab80, 3, {0xe1,0x8e,0xb0,}},
    {0xab81, 3, {0xe1,0x8e,0xb1,}},
    {0xab82, 3, {0xe1,0x8e,0xb2,}},
    {0xab83, 3, {0xe1,0x8e,0xb3,}},
    {0xab84, 3, {0xe1,0x8e,0xb4,}},
    {0xab85, 3, {0xe1,0x8e,0xb5,}},
    {0xab86, 3, {0xe1,0x8e,0xb6,}},
    {0xab87, 3, {0xe1,0x8e,0xb7,}},
    {0xab88, 3, {0xe1,0x8e,0xb8,}},
    {0xab89, 3, {0xe1,0x8e,0xb9,}},
    {0xab8a, 3, {0xe1,0x8e,0xba,}},
    {0xab8b, 3, {0xe1,0x8e,0xbb,}},
    {0xab8c, 3, {0xe1,0x8e,0xbc,}},
    {0xab8d, 3, {0xe1,0x8e,0xbd,}},
    {0xab8e, 3, {0xe1,0x8e,0xbe,}},
    {0xab8f, 3, {0xe1,0x8e,0xbf,}},
    {0xab90, 3, {0xe1,0x8f,0x80,}},
    {0xab91, 3, {0xe1,0x8f,0x81,}},
    {0xab92, 3, {0xe1,0x8f,0x82,}},
    {0xab93, 3, {0xe1,0x8f,0x83,}},
    {0xab94, 3, {0xe1,0x8f,0x84,}},
    {0xab95, 3, {0xe1,0x8f,0x85,}},
    {0xab96, 3, {0xe1,0x8f,0x86,}},
    {0xab97, 3, {0xe1,0x8f,0x87,}},
    {0xab98, 3, {0xe1,0x8f,0x88,}},
    {0xab99, 3, {0xe1,0x8f,0x89,}},
    {0xab9a, 3, {0xe1,0x8f,0x8a,}},
    {0xab9b, 3, {0xe1,0x8f,0x8b,}},
    {0xab9c, 3, {0xe1,0x8f,0x8c,}},
    {0xab9d, 3, {0xe1,0x8f,0x8d,}},
    {0xab9e, 3, {0xe1,0x8f,0x8e,}},
    {0xab9f, 3, {0xe1,0x8f,0x8f,}},
    {0xaba0, 3, {0xe1,0x8f,0x90,}},
    {0xaba1, 3, {0xe1,0x8f,0x91,}},
    {0xaba2, 3, {0xe1,0x8f,0x92,}},
    {0xaba3, 3, {0xe1,0x8f,0x93,}},
    {0xaba4, 3, {0xe1,0x8f,0x94,}},
    {0xaba5, 3, {0xe1,0x8f,0x95,}},
    {0xaba6, 3, {0xe1,0x8f,0x96,}},
    {0xaba7, 3, {0xe1,0x8f,0x97,}},
    {0xaba8, 3, {0xe1,0x8f,0x98,}},
    {0xaba9, 3, {0xe1,0x8f,0x99,}},
    {0xabaa, 3, {0xe1,0x8f,0x9a,}},
    {0xabab, 3, {0xe1,0x8f,0x9b,}},
    {0xabac, 3, {0xe1,0x8f,0x9c,}},
    {0xabad, 3, {0xe1,0x8f,0x9d,}},
    {0xabae, 3, {0xe1,0x8f,0x9e,}},
    {0xabaf, 3, {0xe1,0x8f,0x9f,}},
    {0xabb0, 3, {0xe1,0x8f,0xa0,}},
    {0xabb1, 3, {0xe1,0x8f,0xa1,}},
    {0xabb2, 3, {0xe1,0x8f,0xa2,}},
    {0xabb3, 3, {0xe1,0x8f,0xa3,}},
    {0xabb4, 3, {0xe1,0x8f,0xa4,}},
    {0xabb5, 3, {0xe1,0x8f,0xa5,}},
    {0xabb6, 3, {0xe1,0x8f,0xa6,}},
    {0xabb7, 3, {0xe1,0x8f,0xa7,}},
    {0xabb8, 3, {0xe1,0x8f,0xa8,}},
    {0xabb9, 3, {0xe1,0x8f,0xa9,}},
    {0xabba, 3, {0xe1,0x8f,0xaa,}},
    {0xabbb, 3, {0xe1,0x8f,0xab,}},
    {0xabbc, 3, {0xe1,0x8f,0xac,}},
    {0xabbd, 3, {0xe1,0x8f,0xad,}},
    {0xabbe, 3, {0xe1,0x8f,0xae,}},
    {0xabbf, 3, {0xe1,0x8f,0xaf,}},
    {0xfb00, 2, {0x46,0x46,}},
    {0xfb01, 2, {0x46,0x49,}},
    {0xfb02, 2, {0x46,0x4c,}},
    {0xfb03, 3, {0x46,0x46,0x49,}},
    {0xfb04, 3, {0x46,0x46,0x4c,}},
    {0xfb05, 2, {0x53,0x54,}},
    {0xfb06, 2, {0x53,0x54,}},
    {0xfb13, 4, {0xd5,0x84,0xd5,0x86,}},
    {0xfb14, 4, {0xd5,0x84,0xd4,0xb5,}},
    {0xfb15, 4, {0xd5,0x84,0xd4,0xbb,}},
    {0xfb16, 4, {0xd5,0x8e,0xd5,0x86,}},
    {0xfb17, 4, {0xd5,0x84,0xd4,0xbd,}},
    {0xff41, 3, {0xef,0xbc,0xa1,}},
    {0xff42, 3, {0xef,0xbc,0xa2,}},
    {0xff43, 3, {0xef,0xbc,0xa3,}},
    {0xff44, 3, {0xef,0xbc,0xa4,}},
    {0xff45, 3, {0xef,0xbc,0xa5,}},
    {0xff46, 3, {0xef,0xbc,0xa6,}},
    {0xff47, 3, {0xef,0xbc,0xa7,}},
    {0xff48, 3, {0xef,0xbc,0xa8,}},
    {0xff49, 3, {0xef,0xbc,0xa9,}},
    {0xff4a, 3, {0xef,0xbc,0xaa,}},
    {0xff4b, 3, {0xef,0xbc,0xab,}},
    {0xff4c, 3, {0xef,0xbc,0xac,}},
    {0xff4d, 3, {0xef,0xbc,0xad,}},
    {0xff4e, 3, {0xef,0xbc,0xae,}},
    {0xff4f, 3, {0xef,0xbc,0xaf,}},
    {0xff50, 3, {0xef,0xbc,0xb0,}},
    {0xff51, 3, {0xef,0xbc,0xb1,}},
    {0xff52, 3, {0xef,0xbc,0xb2,}},
    {0xff53, 3, {0xef,0xbc,0xb3,}},
    {0xff54, 3, {0xef,0xbc,0xb4,}},
    {0xff55, 3, {0xef,0xbc,0xb5,}},
    {0xff56, 3, {0xef,0xbc,0xb6,}},
    {0xff57, 3, {0xef,0xbc,0xb7,}},
    {0xff58, 3, {0xef,0xbc,0xb8,}},
    {0xff59, 3, {0xef,0xbc,0xb9,}},
    {0xff5a, 3, {0xef,0xbc,0xba,}},
    {0x10428, 4, {0xf0,0x90,0x90,0x80,}},
    {0x10429, 4, {0xf0,0x90,0x90,0x81,}},
    {0x1042a, 4, {0xf0,0x90,0x90,0x82,}},
    {0x1042b, 4, {0xf0,0x90,0x90,0x83,}},
    {0x1042c, 4, {0xf0,0x90,0x90,0x84,}},
    {0x1042d, 4, {0xf0,0x90,0x90,0x85,}},
    {0x1042e, 4, {0xf0,0x90,0x90,0x86,}},
    {0x1042f, 4, {0xf0,0x90,0x90,0x87,}},
    {0x10430, 4, {0xf0,0x90,0x90,0x88,}},
    {0x10431, 4, {0xf0,0x90,0x90,0x89,}},
    {0x10432, 4, {0xf0,0x90,0x90,0x8a,}},
    {0x10433, 4, {0xf0,0x90,0x90,0x8b,}},
    {0x10434, 4, {0xf0,0x90,0x90,0x8c,}},
    {0x10435, 4, {0xf0,0x90,0x90,0x8d,}},
    {0x10436, 4, {0xf0,0x90,0x90,0x8e,}},
    {0x10437, 4, {0xf0,0x90,0x90,0x8f,}},
    {0x10438, 4, {0xf0,0x90,0x90,0x90,}},
    {0x10439, 4, {0xf0,0x90,0x90,0x91,}},
    {0x1043a, 4, {0xf0,0x90,0x90,0x92,}},
    {0x1043b, 4, {0xf0,0x90,0x90,0x93,}},
    {0x1043c, 4, {0xf0,0x90,0x90,0x94,}},
    {0x1043d, 4, {0xf0,0x90,0x90,0x95,}},
    {0x1043e, 4, {0xf0,0x90,0x90,0x96,}},
    {0x1043f, 4, {0xf0,0x90,0x90,0x97,}},
    {0x10440, 4, {0xf0,0x90,0x90,0x98,}},
    {0x10441, 4, {0xf0,0x90,0x90,0x99,}},
    {0x10442, 4, {0xf0,0x90,0x90,0x9a,}},
    {0x10443, 4, {0xf0,0x90,0x90,0x9b,}},
    {0x10444, 4, {0xf0,0x90,0x90,0x9c,}},
    {0x10445, 4, {0xf0,0x90,0x90,0x9d,}},
    {0x10446, 4, {0xf0,0x90,0x90,0x9e,}},
    {0x10447, 4, {0xf0,0x90,0x90,0x9f,}},
    {0x10448, 4, {0xf0,0x90,0x90,0xa0,}},
    {0x10449, 4, {0xf0,0x90,0x90,0xa1,}},
    {0x1044a, 4, {0xf0,0x90,0x90,0xa2,}},
    {0x1044b, 4, {0xf0,0x90,0x90,0xa3,}},
    {0x1044c, 4, {0xf0,0x90,0x90,0xa4,}},
    {0x1044d, 4, {0xf0,0x90,0x90,0xa5,}},
    {0x1044e, 4, {0xf0,0x90,0x90,0xa6,}},
    {0x1044f, 4, {0xf0,0x90,0x90,0xa7,}},
    {0x104d8, 4, {0xf0,0x90,0x92,0xb0,}},
    {0x104d9, 4, {0xf0,0x90,0x92,0xb1,}},
    {0x104da, 4, {0xf0,0x90,0x92,0xb2,}},
    {0x104db, 4, {0xf0,0x90,0x92,0xb3,}},
    {0x104dc, 4, {0xf0,0x90,0x92,0xb4,}},
    {0x104dd, 4, {0xf0,0x90,0x92,0xb5,}},
    {0x104de, 4, {0xf0,0x90,0x92,0xb6,}},
    {0x104df, 4, {0xf0,0x90,0x92,0xb7,}},
    {0x104e0, 4, {0xf0,0x90,0x92,0xb8,}},
    {0x104e1, 4, {0xf0,0x90,0x92,0xb9,}},
    {0x104e2, 4, {0xf0,0x90,0x92,0xba,}},
    {0x104e3, 4, {0xf0,0x90,0x92,0xbb,}},
    {0x104e4, 4, {0xf0,0x90,0x92,0xbc,}},
    {0x104e5, 4, {0xf0,0x90,0x92,0xbd,}},
    {0x104e6, 4, {0xf0,0x90,0x92,0xbe,}},
    {0x104e7, 4, {0xf0,0x90,0x92,0xbf,}},
    {0x104e8, 4, {0xf0,0x90,0x93,0x80,}},
    {0x104e9, 4, {0xf0,0x90,0x93,0x81,}},
    {0x104ea, 4, {0xf0,0x90,0x93,0x82,}},
    {0x104eb, 4, {0xf0,0x90,0x93,0x83,}},
    {0x104ec, 4, {0xf0,0x90,0x93,0x84,}},
    {0x104ed, 4, {0xf0,0x90,0x93,0x85,}},
    {0x104ee, 4, {0xf0,0x90,0x93,0x86,}},
    {0x104ef, 4, {0xf0,0x90,0x93,0x87,}},
    {0x104f0, 4, {0xf0,0x90,0x93,0x88,}},
    {0x104f1, 4, {0xf0,0x90,0x93,0x89,}},
    {0x104f2, 4, {0xf0,0x90,0x93,0x8a,}},
    {0x104f3, 4, {0xf0,0x90,0x93,0x8b,}},
    {0x104f4, 4, {0xf0,0x90,0x93,0x8c,}},
    {0x104f5, 4, {0xf0,0x90,0x93,0x8d,}},
    {0x104f6, 4, {0xf0,0x90,0x93,0x8e,}},
    {0x104f7, 4, {0xf0,0x90,0x93,0x8f,}},
    {0x104f8, 4, {0xf0,0x90,0x93,0x90,}},
    {0x104f9, 4, {0xf0,0x90,0x93,0x91,}},
    {0x104fa, 4, {0xf0,0x90,0x93,0x92,}},
    {0x104fb, 4, {0xf0,0x90,0x93,0x93,}},
    {0x10597, 4, {0xf0,0x90,0x95,0xb0,}},
    {0x10598, 4, {0xf0,0x90,0x95,0xb1,}},
    {0x10599, 4, {0xf0,0x90,0x95,0xb2,}},
    {0x1059a, 4, {0xf0,0x90,0x95,0xb3,}},
    {0x1059b, 4, {0xf0,0x90,0x95,0xb4,}},
    {0x1059c, 4, {0xf0,0x90,0x95,0xb5,}},
    {0x1059d, 4, {0xf0,0x90,0x95,0xb6,}},
    {0x1059e, 4, {0xf0,0x90,0x95,0xb7,}},
    {0x1059f, 4, {0xf0,0x90,0x95,0xb8,}},
    {0x105a0, 4, {0xf0,0x90,0x95,0xb9,}},
    {0x105a1, 4, {0xf0,0x90,0x95,0xba,}},
    {0x105a3, 4, {0xf0,0x90,0x95,0xbc,}},
    {0x105a4, 4, {0xf0,0x90,0x95,0xbd,}},
    {0x105a5, 4, {0xf0,0x90,0x95,0xbe,}},
    {0x105a6, 4, {0xf0,0x90,0x95,0xbf,}},
    {0x105a7, 4, {0xf0,0x90,0x96,0x80,}},
    {0x105a8, 4, {0xf0,0x90,0x96,0x81,}},
    {0x105a9, 4, {0xf0,0x90,0x96,0x82,}},
    {0x105aa, 4, {0xf0,0x90,0x96,0x83,}},
    {0x105ab, 4, {0xf0,0x90,0x96,0x84,}},
    {0x105ac, 4, {0xf0,0x90,0x96,0x85,}},
    {0x105ad, 4, {0xf0,0x90,0x96,0x86,}},
    {0x105ae, 4, {0xf0,0x90,0x96,0x87,}},
    {0x105af, 4, {0xf0,0x90,0x96,0x88,}},
    {0x105b0, 4, {0xf0,0x90,0x96,0x89,}},
    {0x105b1, 4, {0xf0,0x90,0x96,0x8a,}},
    {0x105b3, 4, {0xf0,0x90,0x96,0x8c,}},
    {0x105b4, 4, {0xf0,0x90,0x96,0x8d,}},
    {0x105b5, 4, {0xf0,0x90,0x96,0x8e,}},
    {0x105b6, 4, {0xf0,0x90,0x96,0x8f,}},
    {0x105b7, 4, {0xf0,0x90,0x96,0x90,}},
    {0x105b8, 4, {0xf0,0x90,0x96,0x91,}},
    {0x105b9, 4, {0xf0,0x90,0x96,0x92,}},
    {0x105bb, 4, {0xf0,0x90,0x96,0x94,}},
    {0x105bc, 4, {0xf0,0x90,0x96,0x95,}},
    {0x10cc0, 4, {0xf0,0x90,0xb2,0x80,}},
    {0x10cc1, 4, {0xf0,0x90,0xb2,0x81,}},
    {0x10cc2, 4, {0xf0,0x90,0xb2,0x82,}},
    {0x10cc3, 4, {0xf0,0x90,0xb2,0x83,}},
    {0x10cc4, 4, {0xf0,0x90,0xb2,0x84,}},
    {0x10cc5, 4, {0xf0,0x90,0xb2,0x85,}},
    {0x10cc6, 4, {0xf0,0x90,0xb2,0x86,}},
    {0x10cc7, 4, {0xf0,0x90,0xb2,0x87,}},
    {0x10cc8, 4, {0xf0,0x90,0xb2,0x88,}},
    {0x10cc9, 4, {0xf0,0x90,0xb2,0x89,}},
    {0x10cca, 4, {0xf0,0x90,0xb2,0x8a,}},
    {0x10ccb, 4, {0xf0,0x90,0xb2,0x8b,}},
    {0x10ccc, 4, {0xf0,0x90,0xb2,0x8c,}},
    {0x10ccd, 4, {0xf0,0x90,0xb2,0x8d,}},
    {0x10cce, 4, {0xf0,0x90,0xb2,0x8e,}},
    {0x10ccf, 4, {0xf0,0x90,0xb2,0x8f,}},
    {0x10cd0, 4, {0xf0,0x90,0xb2,0x90,}},
    {0x10cd1, 4, {0xf0,0x90,0xb2,0x91,}},
    {0x10cd2, 4, {0xf0,0x90,0xb2,0x92,}},
    {0x10cd3, 4, {0xf0,0x90,0xb2,0x93,}},
    {0x10cd4, 4, {0xf0,0x90,0xb2,0x94,}},
    {0x10cd5, 4, {0xf0,0x90,0xb2,0x95,}},
    {0x10cd6, 4, {0xf0,0x90,0xb2,0x96,}},
    {0x10cd7, 4, {0xf0,0x90,0xb2,0x97,}},
    {0x10cd8, 4, {0xf0,0x90,0xb2,0x98,}},
    {0x10cd9, 4, {0xf0,0x90,0xb2,0x99,}},
    {0x10cda, 4, {0xf0,0x90,0xb2,0x9a,}},
    {0x10cdb, 4, {0xf0,0x90,0xb2,0x9b,}},
    {0x10cdc, 4, {0xf0,0x90,0xb2,0x9c,}},
    {0x10cdd, 4, {0xf0,0x90,0xb2,0x9d,}},
    {0x10cde, 4, {0xf0,0x90,0xb2,0x9e,}},
    {0x10cdf, 4, {0xf0,0x90,0xb2,0x9f,}},
    {0x10ce0, 4, {0xf0,0x90,0xb2,0xa0,}},
    {0x10ce1, 4, {0xf0,0x90,0xb2,0xa1,}},
    {0x10ce2, 4, {0xf0,0x90,0xb2,0xa2,}},
    {0x10ce3, 4, {0xf0,0x90,0xb2,0xa3,}},
    {0x10ce4, 4, {0xf0,0x90,0xb2,0xa4,}},
    {0x10ce5, 4, {0xf0,0x90,0xb2,0xa5,}},
    {0x10ce6, 4, {0xf0,0x90,0xb2,0xa6,}},
    {0x10ce7, 4, {0xf0,0x90,0xb2,0xa7,}},
    {0x10ce8, 4, {0xf0,0x90,0xb2,0xa8,}},
    {0x10ce9, 4, {0xf0,0x90,0xb2,0xa9,}},
    {0x10cea, 4, {0xf0,0x90,0xb2,0xaa,}},
    {0x10ceb, 4, {0xf0,0x90,0xb2,0xab,}},
    {0x10cec, 4, {0xf0,0x90,0xb2,0xac,}},
    {0x10ced, 4, {0xf0,0x90,0xb2,0xad,}},
    {0x10cee, 4, {0xf0,0x90,0xb2,0xae,}},
    {0x10cef, 4, {0xf0,0x90,0xb2,0xaf,}},
    {0x10cf0, 4, {0xf0,0x90,0xb2,0xb0,}},
    {0x10cf1, 4, {0xf0,0x90,0xb2,0xb1,}},
    {0x10cf2, 4, {0xf0,0x90,0xb2,0xb2,}},
    {0x118c0, 4, {0xf0,0x91,0xa2,0xa0,}},
    {0x118c1, 4, {0xf0,0x91,0xa2,0xa1,}},
    {0x118c2, 4, {0xf0,0x91,0xa2,0xa2,}},
    {0x118c3, 4, {0xf0,0x91,0xa2,0xa3,}},
    {0x118c4, 4, {0xf0,0x91,0xa2,0xa4,}},
    {0x118c5, 4, {0xf0,0x91,0xa2,0xa5,}},
    {0x118c6, 4, {0xf0,0x91,0xa2,0xa6,}},
    {0x118c7, 4, {0xf0,0x91,0xa2,0xa7,}},
    {0x118c8, 4, {0xf0,0x91,0xa2,0xa8,}},
    {0x118c9, 4, {0xf0,0x91,0xa2,0xa9,}},
    {0x118ca, 4, {0xf0,0x91,0xa2,0xaa,}},
    {0x118cb, 4, {0xf0,0x91,0xa2,0xab,}},
    {0x118cc, 4, {0xf0,0x91,0xa2,0xac,}},
    {0x118cd, 4, {0xf0,0x91,0xa2,0xad,}},
    {0x118ce, 4, {0xf0,0x91,0xa2,0xae,}},
    {0x118cf, 4, {0xf0,0x91,0xa2,0xaf,}},
    {0x118d0, 4, {0xf0,0x91,0xa2,0xb0,}},
    {0x118d1, 4, {0xf0,0x91,0xa2,0xb1,}},
    {0x118d2, 4, {0xf0,0x91,0xa2,0xb2,}},
    {0x118d3, 4, {0xf0,0x91,0xa2,0xb3,}},
    {0x118d4, 4, {0xf0,0x91,0xa2,0xb4,}},
    {0x118d5, 4, {0xf0,0x91,0xa2,0xb5,}},
    {0x118d6, 4, {0xf0,0x91,0xa2,0xb6,}},
    {0x118d7, 4, {0xf0,0x91,0xa2,0xb7,}},
    {0x118d8, 4, {0xf0,0x91,0xa2,0xb8,}},
    {0x118d9, 4, {0xf0,0x91,0xa2,0xb9,}},
    {0x118da, 4, {0xf0,0x91,0xa2,0xba,}},
    {0x118db, 4, {0xf0,0x91,0xa2,0xbb,}},
    {0x118dc, 4, {0xf0,0x91,0xa2,0xbc,}},
    {0x118dd, 4, {0xf0,0x91,0xa2,0xbd,}},
    {0x118de, 4, {0xf0,0x91,0xa2,0xbe,}},
    {0x118df, 4, {0xf0,0x91,0xa2,0xbf,}},
    {0x16e60, 4, {0xf0,0x96,0xb9,0x80,}},
    {0x16e61, 4, {0xf0,0x96,0xb9,0x81,}},
    {0x16e62, 4, {0xf0,0x96,0xb9,0x82,}},
    {0x16e63, 4, {0xf0,0x96,0xb9,0x83,}},
    {0x16e64, 4, {0xf0,0x96,0xb9,0x84,}},
    {0x16e65, 4, {0xf0,0x96,0xb9,0x85,}},
    {0x16e66, 4, {0xf0,0x96,0xb9,0x86,}},
    {0x16e67, 4, {0xf0,0x96,0xb9,0x87,}},
    {0x16e68, 4, {0xf0,0x96,0xb9,0x88,}},
    {0x16e69, 4, {0xf0,0x96,0xb9,0x89,}},
    {0x16e6a, 4, {0xf0,0x96,0xb9,0x8a,}},
    {0x16e6b, 4, {0xf0,0x96,0xb9,0x8b,}},
    {0x16e6c, 4, {0xf0,0x96,0xb9,0x8c,}},
    {0x16e6d, 4, {0xf0,0x96,0xb9,0x8d,}},
    {0x16e6e, 4, {0xf0,0x96,0xb9,0x8e,}},
    {0x16e6f, 4, {0xf0,0x96,0xb9,0x8f,}},
    {0x16e70, 4, {0xf0,0x96,0xb9,0x90,}},
    {0x16e71, 4, {0xf0,0x96,0xb9,0x91,}},
    {0x16e72, 4, {0xf0,0x96,0xb9,0x92,}},
    {0x16e73, 4, {0xf0,0x96,0xb9,0x93,}},
    {0x16e74, 4, {0xf0,0x96,0xb9,0x94,}},
    {0x16e75, 4, {0xf0,0x96,0xb9,0x95,}},
    {0x16e76, 4, {0xf0,0x96,0xb9,0x96,}},
    {0x16e77, 4, {0xf0,0x96,0xb9,0x97,}},
    {0x16e78, 4, {0xf0,0x96,0xb9,0x98,}},
    {0x16e79, 4, {0xf0,0x96,0xb9,0x99,}},
    {0x16e7a, 4, {0xf0,0x96,0xb9,0x9a,}},
    {0x16e7b, 4, {0xf0,0x96,0xb9,0x9b,}},
    {0x16e7c, 4, {0xf0,0x96,0xb9,0x9c,}},
    {0x16e7d, 4, {0xf0,0x96,0xb9,0x9d,}},
    {0x16e7e, 4, {0xf0,0x96,0xb9,0x9e,}},
    {0x16e7f, 4, {0xf0,0x96,0xb9,0x9f,}},
    {0x1e922, 4, {0xf0,0x9e,0xa4,0x80,}},
    {0x1e923, 4, {0xf0,0x9e,0xa4,0x81,}},
    {0x1e924, 4, {0xf0,0x9e,0xa4,0x82,}},
    {0x1e925, 4, {0xf0,0x9e,0xa4,0x83,}},
    {0x1e926, 4, {0xf0,0x9e,0xa4,0x84,}},
    {0x1e927, 4, {0xf0,0x9e,0xa4,0x85,}},
    {0x1e928, 4, {0xf0,0x9e,0xa4,0x86,}},
    {0x1e929, 4, {0xf0,0x9e,0xa4,0x87,}},
    {0x1e92a, 4, {0xf0,0x9e,0xa4,0x88,}},
    {0x1e92b, 4, {0xf0,0x9e,0xa4,0x89,}},
    {0x1e92c, 4, {0xf0,0x9e,0xa4,0x8a,}},
    {0x1e92d, 4, {0xf0,0x9e,0xa4,0x8b,}},
    {0x1e92e, 4, {0xf0,0x9e,0xa4,0x8c,}},
    {0x1e92f, 4, {0xf0,0x9e,0xa4,0x8d,}},
    {0x1e930, 4, {0xf0,0x9e,0xa4,0x8e,}},
    {0x1e931, 4, {0xf0,0x9e,0xa4,0x8f,}},
    {0x1e932, 4, {0xf0,0x9e,0xa4,0x90,}},
    {0x1e933, 4, {0xf0,0x9e,0xa4,0x91,}},
    {0x1e934, 4, {0xf0,0x9e,0xa4,0x92,}},
    {0x1e935, 4, {0xf0,0x9e,0xa4,0x93,}},
    {0x1e936, 4, {0xf0,0x9e,0xa4,0x94,}},
    {0x1e937, 4, {0xf0,0x9e,0xa4,0x95,}},
    {0x1e938, 4, {0xf0,0x9e,0xa4,0x96,}},
    {0x1e939, 4, {0xf0,0x9e,0xa4,0x97,}},
    {0x1e93a, 4, {0xf0,0x9e,0xa4,0x98,}},
    {0x1e93b, 4, {0xf0,0x9e,0xa4,0x99,}},
    {0x1e93c, 4, {0xf0,0x9e,0xa4,0x9a,}},
    {0x1e93d, 4, {0xf0,0x9e,0xa4,0x9b,}},
    {0x1e93e, 4, {0xf0,0x9e,0xa4,0x9c,}},
    {0x1e93f, 4, {0xf0,0x9e,0xa4,0x9d,}},
    {0x1e940, 4, {0xf0,0x9e,0xa4,0x9e,}},
    {0x1e941, 4, {0xf0,0x9e,0xa4,0x9f,}},
    {0x1e942, 4, {0xf0,0x9e,0xa4,0xa0,}},
    {0x1e943, 4, {0xf0,0x9e,0xa4,0xa1,}},
};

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

typedef struct {
    int64_t tag;
    uint64_t bits;
} RecordField;

typedef struct {
    size_t length;
    RecordField fields[];
} Record;

void *necrosis_rt_own_record(const Record *source) {
    return own_copy(source, sizeof(Record) + source->length * sizeof(RecordField), KIND_RECORD);
}

void *necrosis_rt_read_owned_record(const OwnerAllocation *owner) {
    const Record *source = owner->value;
    return read_owner_copy(owner, sizeof(Record) + source->length * sizeof(RecordField));
}

void *necrosis_rt_record_new(int64_t count) {
    if (count < 0 || (uint64_t)count > (SIZE_MAX - sizeof(Record)) / sizeof(RecordField)) {
        necrosis_rt_lesion_exit("lesion: invalid record size");
    }
    size_t length = (size_t)count;
    size_t bytes = length * sizeof(RecordField);
    Record *record = object_alloc(sizeof(Record) + bytes, KIND_RECORD);
    record->length = length;
    memset(record->fields, 0, bytes);
    return record;
}

static RecordField *record_field(Record *record, int64_t index) {
    if (index < 0 || (uint64_t)index >= record->length) {
        necrosis_rt_lesion_exit("lesion: record field index is out of bounds");
    }
    return &record->fields[index];
}

/* Takes over one reference to a counted field. */
void necrosis_rt_record_set(void *handle, int64_t index, int64_t tag, uint64_t bits) {
    RecordField *field = record_field(handle, index);
    if (field->tag != 0) {
        necrosis_rt_lesion_exit("lesion: record field is already initialized");
    }
    *field = (RecordField){.tag = tag, .bits = bits};
}

uint64_t necrosis_rt_record_get(void *handle, int64_t index, int64_t tag) {
    const RecordField *field = record_field(handle, index);
    if (field->tag != tag) {
        necrosis_rt_lesion_exit("lesion: record field tissue does not match");
    }
    return field->bits;
}

/* Included last: walks the handles stored inside each native object. */

typedef void (*Visitor)(const void *handle, ObjectHeader **pending);

static void visit_payload(int64_t tag, uint64_t bits, Visitor visit, ObjectHeader **pending) {
    if (is_counted(tag)) {
        visit((const void *)(uintptr_t)bits, pending);
    }
}

static void visit_children(void *value, ObjectKind kind, Visitor visit, ObjectHeader **pending) {
    switch (kind) {
    case KIND_NONE:
    case KIND_STRING:
        break;
    case KIND_RECORD: {
        const Record *record = value;
        for (size_t i = 0; i < record->length; i++) {
            visit_payload(record->fields[i].tag, record->fields[i].bits, visit, pending);
        }
        break;
    }
    case KIND_OPTION: {
        const Option *option = value;
        visit_payload(option->tag, option->bits, visit, pending);
        break;
    }
    case KIND_RESULT: {
        const Result *result = value;
        visit_payload(result->tag, result->bits, visit, pending);
        break;
    }
    case KIND_VECTOR: {
        const Vector *vector = value;
        for (size_t i = 0; is_counted(vector->tag) && i < vector->length; i++) {
            visit_payload(vector->tag, vector->values[i], visit, pending);
        }
        break;
    }
    case KIND_MAP: {
        const Map *map = value;
        if (!is_counted(map->key_tag) && !is_counted(map->value_tag)) {
            break;
        }
        for (size_t i = 0; i < map->capacity; i++) {
            const MapEntry *entry = &map->entries[i];
            if (entry->mark) {
                visit_payload(map->key_tag, entry->key, visit, pending);
                visit_payload(map->value_tag, entry->value, visit, pending);
            }
        }
        break;
    }
    case KIND_QUEUE: {
        const Queue *queue = value;
        for (size_t i = 0; is_counted(queue->tag) && i < queue->length; i++) {
            uint64_t bits = queue->values[queue_place(queue, i)];
            visit_payload(queue->tag, bits, visit, pending);
        }
        break;
    }
    }
}

static void retain_child(const void *handle, ObjectHeader **pending) {
    (void)pending;
    necrosis_rt_retain(handle);
}

static void retain_children(void *value, ObjectKind kind) {
    visit_children(value, kind, retain_child, NULL);
}

#ifndef NECROSIS_OWN_MEMORY

static void release_children(void *value, ObjectKind kind, ObjectHeader **pending) {
    visit_children(value, kind, drop_reference, pending);
}

/* Only unowned collections reach this; owners free their region instead. */
static void release_buffers(void *value, ObjectKind kind) {
    if (kind == KIND_VECTOR) {
        const Vector *vector = value;
        block_free(vector->values, vector->capacity * sizeof(*vector->values));
    } else if (kind == KIND_MAP) {
        const Map *map = value;
        block_free(map->entries, map->capacity * sizeof(*map->entries));
    } else if (kind == KIND_QUEUE) {
        const Queue *queue = value;
        block_free(queue->values, queue->capacity * sizeof(*queue->values));
    }
}

#else

/* The offsets that runtime/src/counts.nc has as numbers. */
#define EXPECT_OFFSET(type, field, offset) \
    _Static_assert(offsetof(type, field) == (offset), "runtime/src/counts.nc depends on this offset")

EXPECT_OFFSET(ObjectHeader, count, 0);
EXPECT_OFFSET(ObjectHeader, kind, 4);
EXPECT_OFFSET(ObjectHeader, size_class, 6);
EXPECT_OFFSET(ObjectHeader, next, 8);
EXPECT_OFFSET(Record, length, 0);
EXPECT_OFFSET(Record, fields, 8);
EXPECT_OFFSET(RecordField, tag, 0);
EXPECT_OFFSET(RecordField, bits, 8);
_Static_assert(sizeof(RecordField) == 16, "runtime/src/counts.nc depends on this size");
EXPECT_OFFSET(Option, tag, 0);
EXPECT_OFFSET(Option, bits, 8);
EXPECT_OFFSET(Result, tag, 0);
EXPECT_OFFSET(Result, bits, 8);
EXPECT_OFFSET(Vector, length, 0);
EXPECT_OFFSET(Vector, capacity, 8);
EXPECT_OFFSET(Vector, values, 16);
EXPECT_OFFSET(Vector, tag, 24);
EXPECT_OFFSET(Map, capacity, 8);
EXPECT_OFFSET(Map, entries, 16);
EXPECT_OFFSET(Map, key_tag, 24);
EXPECT_OFFSET(Map, value_tag, 32);
EXPECT_OFFSET(Map, is_crowded, 48);
_Static_assert(sizeof(Map) == 56, "runtime/src/maps.nc depends on this size");
EXPECT_OFFSET(MapEntry, key, 0);
EXPECT_OFFSET(MapEntry, value, 8);
EXPECT_OFFSET(MapEntry, mark, 16);
_Static_assert(sizeof(MapEntry) == 24, "runtime/src/counts.nc depends on this size");
EXPECT_OFFSET(Queue, head, 0);
EXPECT_OFFSET(Queue, length, 8);
EXPECT_OFFSET(Queue, capacity, 16);
EXPECT_OFFSET(Queue, values, 24);
EXPECT_OFFSET(Queue, tag, 32);

#endif
static inline int64_t necrosis_bootstrap_signed_value(uint64_t bits) {
  int64_t value;
  memcpy(&value, &bits, sizeof(value));
  return value;
}
static inline uint64_t necrosis_bootstrap_shl(uint64_t bits, uint64_t places) {
  return bits << (places & 63);
}
static inline uint64_t necrosis_bootstrap_shr(uint64_t bits, uint64_t places) {
  uint64_t sign = UINT64_C(0) - (bits >> 63);
  return ((bits ^ sign) >> (places & 63)) ^ sign;
}
static inline void *necrosis_bootstrap_hold(const void *handle) {
  return (void *)(uintptr_t)handle;
}
static inline void *necrosis_bootstrap_share(const void *handle) {
  necrosis_rt_retain(handle);
  return (void *)(uintptr_t)handle;
}
static inline void necrosis_bootstrap_set(void **slot, const void *handle) {
  const void *previous = *slot;
  *slot = (void *)(uintptr_t)handle;
  necrosis_rt_release(previous);
}
static inline void *necrosis_bootstrap_take(void **slot) {
  void *value = *slot;
  *slot = NULL;
  return value;
}
static inline void necrosis_bootstrap_replace(void **slot, void *owner) {
  void *previous = *slot;
  *slot = owner;
  necrosis_rt_drop_owned(previous);
}
static void necrosis_bootstrap_rite_0(void);
static void necrosis_bootstrap_rite_1(uint64_t);
static uint64_t necrosis_bootstrap_rite_2(uint64_t);
static uint64_t necrosis_bootstrap_rite_3(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_4(uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_20(uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_21(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_22(uint64_t);
static void necrosis_bootstrap_rite_23(void);
static uint64_t necrosis_bootstrap_rite_24(void);
static void necrosis_bootstrap_rite_25(uint64_t);
static void necrosis_bootstrap_rite_26(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_27(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_28(uint64_t, uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_29(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_30(uint64_t);
static void necrosis_bootstrap_rite_31(uint64_t);
static void necrosis_bootstrap_rite_32(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_33(uint64_t);
static void necrosis_bootstrap_rite_34(uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_35(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_36(uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_37(uint64_t, uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_38(uint64_t);
static void necrosis_bootstrap_rite_39(void);
static void necrosis_bootstrap_rite_40(uint64_t);
static uint64_t necrosis_bootstrap_rite_41(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_42(void);
static void necrosis_bootstrap_rite_43(void);
static void necrosis_bootstrap_rite_50(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_51(uint64_t);
static void necrosis_bootstrap_rite_52(uint64_t);
static void necrosis_bootstrap_rite_53(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_54(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_55(uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_56(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_57(uint64_t, uint64_t *);
static void necrosis_bootstrap_rite_58(uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_66(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_67(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_68(uint64_t, uint64_t, uint64_t *);
static void necrosis_bootstrap_rite_69(void);
static void necrosis_bootstrap_rite_78(uint64_t, uint64_t, uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_79(uint64_t, uint64_t, uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_80(uint64_t, uint64_t, uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_81(uint64_t, uint64_t, uint64_t, uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_82(uint64_t);
static void necrosis_bootstrap_rite_83(uint64_t, uint64_t, uint64_t *);
static void necrosis_bootstrap_rite_84(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_85(uint64_t, uint64_t, uint64_t *);
static void necrosis_bootstrap_rite_86(uint64_t, uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_87(void);
static void necrosis_bootstrap_rite_88(uint64_t, uint64_t, uint64_t *);
static void necrosis_bootstrap_rite_89(uint64_t);
static void necrosis_bootstrap_rite_90(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_91(void);
static uint64_t necrosis_bootstrap_rite_92(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_93(uint64_t);
static uint64_t necrosis_bootstrap_rite_94(uint64_t);
static uint64_t necrosis_bootstrap_rite_95(void);
static uint64_t necrosis_bootstrap_rite_96(uint64_t);
static uint64_t necrosis_bootstrap_rite_97(void);
static uint64_t necrosis_bootstrap_rite_98(void);
static uint64_t necrosis_bootstrap_rite_99(void);
static uint64_t necrosis_bootstrap_rite_100(void);
static uint64_t necrosis_bootstrap_rite_101(void);
static uint64_t necrosis_bootstrap_rite_102(void);
static uint64_t necrosis_bootstrap_rite_103(void);
static uint64_t necrosis_bootstrap_rite_104(uint64_t, uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_105(uint64_t, uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_106(void);
static uint64_t necrosis_bootstrap_rite_107(uint64_t, uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_108(uint64_t);
static uint64_t necrosis_bootstrap_rite_109(void);
static uint64_t necrosis_bootstrap_rite_110(uint64_t);
static void necrosis_bootstrap_rite_111(void);
static uint64_t necrosis_bootstrap_rite_112(void);
static void necrosis_bootstrap_rite_113(void);
static uint64_t necrosis_bootstrap_rite_114(void);
static uint64_t necrosis_bootstrap_rite_115(void);
static uint64_t necrosis_bootstrap_rite_116(uint64_t);
static uint64_t necrosis_bootstrap_rite_117(uint64_t);
static uint64_t necrosis_bootstrap_rite_118(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_119(void);
static uint64_t necrosis_bootstrap_rite_120(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_121(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_122(uint64_t, uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_123(uint64_t);
static uint64_t necrosis_bootstrap_rite_124(uint64_t);
static uint64_t necrosis_bootstrap_rite_125(uint64_t);
static uint64_t necrosis_bootstrap_rite_126(uint64_t);
static uint64_t necrosis_bootstrap_rite_127(uint64_t);
static uint64_t necrosis_bootstrap_rite_128(uint64_t);
static uint64_t necrosis_bootstrap_rite_129(uint64_t);
static uint64_t necrosis_bootstrap_rite_130(void);
static uint64_t necrosis_bootstrap_rite_131(void);
static void necrosis_bootstrap_rite_132(void);
static uint64_t necrosis_bootstrap_rite_133(uint64_t, uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_134(void);
static uint64_t necrosis_bootstrap_rite_135(uint64_t);
static uint64_t necrosis_bootstrap_rite_136(uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_137(uint64_t);
static uint64_t necrosis_bootstrap_rite_138(uint64_t);
static uint64_t necrosis_bootstrap_rite_139(uint64_t);
static uint64_t necrosis_bootstrap_rite_189(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_190(uint64_t, uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_191(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_192(uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_193(uint64_t, uint64_t, uint64_t *);
static uint64_t necrosis_bootstrap_rite_194(uint64_t);
static uint64_t necrosis_bootstrap_rite_195(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_196(uint64_t *);
static uint64_t necrosis_bootstrap_rite_197(uint64_t *);
static uint64_t necrosis_bootstrap_rite_198(uint64_t, uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_199(uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_200(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_201(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_202(uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_203(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_204(uint64_t);
static uint64_t necrosis_bootstrap_rite_205(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_206(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_207(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_208(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_209(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_210(uint64_t, uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_211(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_212(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_213(uint64_t, uint64_t *, uint64_t);
static void necrosis_bootstrap_rite_214(uint64_t, uint64_t, uint64_t *);
static void necrosis_bootstrap_rite_215(uint64_t, uint64_t, uint64_t, uint64_t *);
static uint64_t necrosis_bootstrap_rite_216(uint64_t, uint64_t *, uint64_t);
static uint64_t necrosis_bootstrap_rite_217(uint64_t, uint64_t, uint64_t *);
static void necrosis_bootstrap_rite_218(uint64_t *);
static void necrosis_bootstrap_rite_219(void);
static void necrosis_bootstrap_rite_220(void);
static void necrosis_bootstrap_rite_221(void);
static void necrosis_bootstrap_rite_222(void);
extern void necrosis_bootstrap_import_0(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_flow_reset");
static void necrosis_bootstrap_rite_0(void) {
  necrosis_bootstrap_import_0();
}
extern void necrosis_bootstrap_import_1(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_borrow_add_origin");
static void necrosis_bootstrap_rite_1(uint64_t l0) {
  necrosis_bootstrap_import_1(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_2(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_flow_count");
static uint64_t necrosis_bootstrap_rite_2(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_2(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_3(int64_t, int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_flow_get");
static uint64_t necrosis_bootstrap_rite_3(uint64_t l0, uint64_t l1) {
  return (uint64_t)necrosis_bootstrap_import_3(necrosis_bootstrap_signed_value(l0), necrosis_bootstrap_signed_value(l1));
}
extern int64_t necrosis_bootstrap_import_4(int64_t, int64_t, int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_flow_put");
static uint64_t necrosis_bootstrap_rite_4(uint64_t l0, uint64_t l1, uint64_t l2) {
  return (uint64_t)necrosis_bootstrap_import_4(necrosis_bootstrap_signed_value(l0), necrosis_bootstrap_signed_value(l1), necrosis_bootstrap_signed_value(l2));
}
static void necrosis_bootstrap_rite_20(uint64_t l0, uint64_t l1, uint64_t l2) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  void * t5;
  t0 = l0;
  t1 = l1;
  t2 = l2;
  t3 = necrosis_bootstrap_rite_4(t0, t1, t2);
  t4 = t3 == UINT64_C(0);
  if (t4) goto b1; else goto b2;
b1: ;
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[45]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 44,
      "\115\111\122\072\040\143\157\165\154\144\040\156\157\164\040\141\154\154\157\143\141\164\145\040\143\157\156\164\162\157\154\055"
      "\146\154\157\167\040\163\143\162\141\164\143\150"};
    t5 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_panic(t5);
b2: ;
  return;
}
static void necrosis_bootstrap_rite_21(uint64_t l0, uint64_t l1) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  t0 = l0;
  t1 = l0;
  t2 = necrosis_bootstrap_rite_2(t1);
  t3 = l1;
  necrosis_bootstrap_rite_20(t0, t2, t3);
  return;
}
static void necrosis_bootstrap_rite_22(uint64_t l0) {
  uint64_t l1;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  necrosis_bootstrap_rite_0();
  t0 = l0;
  l1 = UINT64_C(0);
  goto b1;
b1: ;
  t1 = l1;
  t2 = necrosis_bootstrap_signed_value(t1) < necrosis_bootstrap_signed_value(t0);
  if (t2) goto b2; else goto b3;
b2: ;
  t3 = l1;
  t4 = t3 * UINT64_C(2);
  t5 = UINT64_C(0) - UINT64_C(1);
  necrosis_bootstrap_rite_20(UINT64_C(5), t4, t5);
  t6 = l1;
  t7 = t6 * UINT64_C(2);
  t8 = t7 + UINT64_C(1);
  necrosis_bootstrap_rite_20(UINT64_C(5), t8, UINT64_C(0));
  t9 = l1;
  t10 = t9 + UINT64_C(1);
  l1 = t10;
  goto b1;
b3: ;
  return;
}
static void necrosis_bootstrap_rite_23(void) {
  uint64_t l0;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  l0 = UINT64_C(0);
  goto b1;
b1: ;
  t0 = l0;
  t1 = necrosis_bootstrap_signed_value(t0) < necrosis_bootstrap_signed_value(UINT64_C(4));
  if (t1) goto b2; else goto b3;
b2: ;
  t2 = UINT64_C(0) - UINT64_C(1);
  necrosis_bootstrap_rite_21(UINT64_C(0), t2);
  t3 = l0;
  t4 = t3 + UINT64_C(1);
  l0 = t4;
  goto b1;
b3: ;
  return;
}
static uint64_t necrosis_bootstrap_rite_24(void) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  t0 = necrosis_bootstrap_rite_2(UINT64_C(0));
  t1 = necrosis_rt_div_wrapping(t0, UINT64_C(4));
  t2 = t1 - UINT64_C(1);
  return t2;
}
static void necrosis_bootstrap_rite_25(uint64_t l0) {
  uint64_t l1;
  uint64_t l2;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  t0 = necrosis_bootstrap_rite_24();
  l1 = t0;
  t1 = necrosis_bootstrap_rite_2(UINT64_C(1));
  l2 = t1;
  t2 = l1;
  necrosis_bootstrap_rite_21(UINT64_C(1), t2);
  t3 = l0;
  necrosis_bootstrap_rite_21(UINT64_C(1), t3);
  t4 = l1;
  t5 = t4 * UINT64_C(4);
  t6 = necrosis_bootstrap_rite_3(UINT64_C(0), t5);
  necrosis_bootstrap_rite_21(UINT64_C(1), t6);
  t7 = UINT64_C(0) - UINT64_C(1);
  necrosis_bootstrap_rite_21(UINT64_C(1), t7);
  t8 = l1;
  t9 = t8 * UINT64_C(4);
  t10 = l2;
  necrosis_bootstrap_rite_20(UINT64_C(0), t9, t10);
  return;
}
static void necrosis_bootstrap_rite_26(uint64_t l0, uint64_t l1) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  t0 = l0;
  necrosis_bootstrap_rite_21(UINT64_C(4), t0);
  t1 = necrosis_bootstrap_rite_24();
  necrosis_bootstrap_rite_21(UINT64_C(4), t1);
  t2 = l1;
  necrosis_bootstrap_rite_21(UINT64_C(4), t2);
  return;
}
static void necrosis_bootstrap_rite_27(uint64_t l0, uint64_t l1) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  t0 = l0;
  t1 = t0 * UINT64_C(2);
  t2 = necrosis_bootstrap_rite_24();
  necrosis_bootstrap_rite_20(UINT64_C(5), t1, t2);
  t3 = l0;
  t4 = t3 * UINT64_C(2);
  t5 = t4 + UINT64_C(1);
  t6 = l1;
  necrosis_bootstrap_rite_20(UINT64_C(5), t5, t6);
  return;
}
static void necrosis_bootstrap_rite_28(uint64_t l0, uint64_t l1, uint64_t l2, uint64_t l3) {
  uint64_t l4;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  goto b1;
b1: ;
  t0 = l0;
  t1 = necrosis_bootstrap_rite_2(t0);
  t2 = l1;
  t3 = necrosis_bootstrap_signed_value(t1) <= necrosis_bootstrap_signed_value(t2);
  if (t3) goto b2; else goto b3;
b2: ;
  t4 = l0;
  t5 = UINT64_C(0) - UINT64_C(1);
  necrosis_bootstrap_rite_21(t4, t5);
  goto b1;
b3: ;
  t6 = necrosis_bootstrap_rite_2(UINT64_C(7));
  l4 = t6;
  t7 = necrosis_bootstrap_rite_24();
  necrosis_bootstrap_rite_21(UINT64_C(7), t7);
  t8 = l2;
  necrosis_bootstrap_rite_21(UINT64_C(7), t8);
  t9 = l3;
  necrosis_bootstrap_rite_21(UINT64_C(7), t9);
  t10 = l0;
  t11 = l1;
  t12 = necrosis_bootstrap_rite_3(t10, t11);
  necrosis_bootstrap_rite_21(UINT64_C(7), t12);
  t13 = l0;
  t14 = l1;
  t15 = l4;
  necrosis_bootstrap_rite_20(t13, t14, t15);
  return;
}
static void necrosis_bootstrap_rite_29(uint64_t l0, uint64_t l1) {
  uint64_t t0;
  uint64_t t1;
  t0 = l0;
  t1 = l1;
  necrosis_bootstrap_rite_28(UINT64_C(6), t0, UINT64_C(3), t1);
  return;
}
static void necrosis_bootstrap_rite_30(uint64_t l0) {
  uint64_t t0;
  t0 = l0;
  necrosis_bootstrap_rite_28(UINT64_C(6), t0, UINT64_C(1), UINT64_C(0));
  return;
}
static void necrosis_bootstrap_rite_31(uint64_t l0) {
  uint64_t t0;
  t0 = l0;
  necrosis_bootstrap_rite_28(UINT64_C(6), t0, UINT64_C(2), UINT64_C(0));
  return;
}
static void necrosis_bootstrap_rite_32(uint64_t l0, uint64_t l1) {
  uint64_t t0;
  uint64_t t1;
  t0 = l0;
  t1 = l1;
  necrosis_bootstrap_rite_28(UINT64_C(9), t0, UINT64_C(3), t1);
  return;
}
static void necrosis_bootstrap_rite_33(uint64_t l0) {
  uint64_t t0;
  t0 = l0;
  necrosis_bootstrap_rite_28(UINT64_C(9), t0, UINT64_C(1), UINT64_C(0));
  return;
}
static void necrosis_bootstrap_rite_34(uint64_t l0, uint64_t l1, uint64_t l2) {
  uint64_t l3;
  uint64_t l4;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  void * t13;
  void * t14;
  uint64_t t15;
  void * t16;
  void * t17;
  void * t18;
  uint64_t t19;
  uint64_t t20;
  t0 = l2;
  if (t0) goto b1; else goto b2;
b1: ;
  t1 = l0;
  t2 = necrosis_bootstrap_rite_3(UINT64_C(9), t1);
  l3 = t2;
  t3 = l3;
  t4 = t3 + UINT64_C(1);
  t5 = necrosis_bootstrap_rite_3(UINT64_C(7), t4);
  t6 = t5 == UINT64_C(2);
  if (t6) goto b3; else goto b4;
b2: ;
  goto b8;
b3: ;
  t7 = l3;
  t8 = t7 + UINT64_C(2);
  t9 = necrosis_bootstrap_rite_3(UINT64_C(7), t8);
  t10 = l1;
  t11 = t9 == t10;
  l4 = t11;
  goto b5;
b4: ;
  l4 = 0;
  goto b5;
b5: ;
  t12 = l4;
  if (t12) goto b6; else goto b7;
b6: ;
  t13 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t14 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t13, (uintptr_t)t14);
  t15 = l1;
  t16 = necrosis_bootstrap_hold(necrosis_rt_display_int(t15));
  necrosis_rt_vec_push_bits(t13, (uintptr_t)t16);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[44]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 43,
      "\072\040\157\167\156\145\162\040\151\163\040\155\157\166\145\144\040\155\157\162\145\040\164\150\141\156\040\157\156\143\145\040"
      "\151\156\040\164\150\145\040\143\141\154\154"};
    t17 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t13, (uintptr_t)t17);
  t18 = necrosis_bootstrap_hold(necrosis_rt_format_join(t13));
  necrosis_rt_release(t13);
  necrosis_rt_panic(t18);
b7: ;
  goto b8;
b8: ;
  t19 = l0;
  t20 = l1;
  necrosis_bootstrap_rite_28(UINT64_C(9), t19, UINT64_C(2), t20);
  return;
}
static void necrosis_bootstrap_rite_35(uint64_t l0, uint64_t l1) {
  uint64_t t0;
  uint64_t t1;
  void * t2;
  void * t3;
  uint64_t t4;
  void * t5;
  void * t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  void * t10;
  void * t11;
  void * t12;
  void * t13;
  void * t14;
  uint64_t t15;
  void * t16;
  void * t17;
  uint64_t t18;
  void * t19;
  void * t20;
  void * t21;
  t0 = l0;
  t1 = necrosis_bootstrap_signed_value(t0) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t1) goto b1; else goto b2;
b1: ;
  t2 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t3 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t2, (uintptr_t)t3);
  t4 = l1;
  t5 = necrosis_bootstrap_hold(necrosis_rt_display_int(t4));
  necrosis_rt_vec_push_bits(t2, (uintptr_t)t5);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[19]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 18,
      "\072\040\157\167\156\145\144\040\164\145\155\160\157\162\141\162\171\040"};
    t6 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t2, (uintptr_t)t6);
  t7 = UINT64_C(0) - UINT64_C(1);
  t8 = l0;
  t9 = t7 - t8;
  t10 = necrosis_bootstrap_hold(necrosis_rt_display_int(t9));
  necrosis_rt_vec_push_bits(t2, (uintptr_t)t10);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[32]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 31,
      "\040\151\163\040\156\157\164\040\141\166\141\151\154\141\142\154\145\040\157\156\040\145\166\145\162\171\040\160\141\164\150"};
    t11 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t2, (uintptr_t)t11);
  t12 = necrosis_bootstrap_hold(necrosis_rt_format_join(t2));
  necrosis_rt_release(t2);
  necrosis_rt_panic(t12);
b2: ;
  t13 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t14 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t13, (uintptr_t)t14);
  t15 = l1;
  t16 = necrosis_bootstrap_hold(necrosis_rt_display_int(t15));
  necrosis_rt_vec_push_bits(t13, (uintptr_t)t16);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[9]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 8,
      "\072\040\154\157\143\141\154\040"};
    t17 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t13, (uintptr_t)t17);
  t18 = l0;
  t19 = necrosis_bootstrap_hold(necrosis_rt_display_int(t18));
  necrosis_rt_vec_push_bits(t13, (uintptr_t)t19);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[34]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 33,
      "\040\151\163\040\156\157\164\040\151\156\151\164\151\141\154\151\172\145\144\040\157\156\040\145\166\145\162\171\040\160\141\164"
      "\150"};
    t20 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t13, (uintptr_t)t20);
  t21 = necrosis_bootstrap_hold(necrosis_rt_format_join(t13));
  necrosis_rt_release(t13);
  necrosis_rt_panic(t21);
}
static void necrosis_bootstrap_rite_36(uint64_t l0, uint64_t l1, uint64_t l2, uint64_t l3, uint64_t l4, uint64_t l5) {
  uint64_t l6;
  uint64_t l7;
  uint64_t l8;
  uint64_t l9;
  uint64_t l10;
  uint64_t l11;
  uint64_t l12;
  uint64_t l13;
  uint64_t l14;
  uint64_t l15;
  uint64_t l16;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t t24;
  uint64_t t25;
  uint64_t t26;
  uint64_t t27;
  uint64_t t28;
  uint64_t t29;
  uint64_t t30;
  uint64_t t31;
  uint64_t t32;
  uint64_t t33;
  uint64_t t34;
  uint64_t t35;
  uint64_t t36;
  uint64_t t37;
  uint64_t t38;
  uint64_t t39;
  uint64_t t40;
  uint64_t t41;
  uint64_t t42;
  uint64_t t43;
  uint64_t t44;
  uint64_t t45;
  uint64_t t46;
  uint64_t t47;
  uint64_t t48;
  uint64_t t49;
  uint64_t t50;
  uint64_t t51;
  uint64_t t52;
  uint64_t t53;
  uint64_t t54;
  uint64_t t55;
  uint64_t t56;
  uint64_t t57;
  uint64_t t58;
  uint64_t t59;
  uint64_t t60;
  uint64_t t61;
  uint64_t t62;
  uint64_t t63;
  uint64_t t64;
  uint64_t t65;
  uint64_t t66;
  uint64_t t67;
  uint64_t t68;
  uint64_t t69;
  uint64_t t70;
  uint64_t t71;
  uint64_t t72;
  uint64_t t73;
  uint64_t t74;
  uint64_t t75;
  uint64_t t76;
  uint64_t t77;
  uint64_t t78;
  uint64_t t79;
  uint64_t t80;
  uint64_t t81;
  uint64_t t82;
  uint64_t t83;
  uint64_t t84;
  uint64_t t85;
  uint64_t t86;
  uint64_t t87;
  uint64_t t88;
  uint64_t t89;
  t0 = l5;
  t1 = necrosis_bootstrap_signed_value(t0) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t1) goto b1; else goto b2;
b1: ;
  t2 = l2;
  t3 = t2 * UINT64_C(4);
  t4 = t3 + UINT64_C(2);
  t5 = necrosis_bootstrap_rite_3(UINT64_C(0), t4);
  l6 = t5;
  t6 = l2;
  t7 = l5;
  t8 = t6 == t7;
  if (t8) goto b4; else goto b3;
b2: ;
  t25 = l2;
  t26 = t25 * UINT64_C(2);
  t27 = t26 + UINT64_C(1);
  t28 = necrosis_bootstrap_rite_3(UINT64_C(8), t27);
  t29 = l1;
  t30 = t28 == t29;
  if (t30) goto b12; else goto b13;
b3: ;
  t9 = l6;
  t10 = l5;
  t11 = t10 * UINT64_C(4);
  t12 = t11 + UINT64_C(2);
  t13 = necrosis_bootstrap_rite_3(UINT64_C(0), t12);
  t14 = necrosis_bootstrap_signed_value(t9) < necrosis_bootstrap_signed_value(t13);
  l7 = t14;
  goto b5;
b4: ;
  l7 = 1;
  goto b5;
b5: ;
  t15 = l7;
  if (t15) goto b7; else goto b6;
b6: ;
  t16 = l6;
  t17 = l5;
  t18 = t17 * UINT64_C(4);
  t19 = t18 + UINT64_C(3);
  t20 = necrosis_bootstrap_rite_3(UINT64_C(0), t19);
  t21 = necrosis_bootstrap_signed_value(t16) >= necrosis_bootstrap_signed_value(t20);
  l8 = t21;
  goto b8;
b7: ;
  l8 = 1;
  goto b8;
b8: ;
  t22 = l8;
  if (t22) goto b9; else goto b10;
b9: ;
  t23 = l0;
  t24 = l3;
  necrosis_bootstrap_rite_35(t23, t24);
  goto b11;
b10: ;
  goto b11;
b11: ;
  return;
b12: ;
  return;
b13: ;
  l9 = UINT64_C(1);
  t31 = l2;
  necrosis_bootstrap_rite_20(UINT64_C(2), UINT64_C(0), t31);
  t32 = l2;
  t33 = t32 * UINT64_C(2);
  t34 = t33 + UINT64_C(1);
  t35 = l1;
  necrosis_bootstrap_rite_20(UINT64_C(8), t34, t35);
  goto b14;
b14: ;
  t36 = l9;
  t37 = necrosis_bootstrap_signed_value(t36) > necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t37) goto b15; else goto b16;
b15: ;
  t38 = l9;
  t39 = t38 - UINT64_C(1);
  l9 = t39;
  t40 = l9;
  t41 = necrosis_bootstrap_rite_3(UINT64_C(2), t40);
  l10 = t41;
  t42 = l10;
  t43 = t42 == UINT64_C(0);
  if (t43) goto b17; else goto b18;
b16: ;
  return;
b17: ;
  t44 = l4;
  t45 = !t44;
  l11 = t45;
  goto b19;
b18: ;
  l11 = 0;
  goto b19;
b19: ;
  t46 = l11;
  if (t46) goto b20; else goto b21;
b20: ;
  t47 = l0;
  t48 = l3;
  necrosis_bootstrap_rite_35(t47, t48);
  goto b22;
b21: ;
  goto b22;
b22: ;
  t49 = l10;
  t50 = t49 * UINT64_C(4);
  t51 = t50 + UINT64_C(1);
  t52 = necrosis_bootstrap_rite_3(UINT64_C(0), t51);
  l12 = t52;
  goto b23;
b23: ;
  t53 = l12;
  t54 = necrosis_bootstrap_signed_value(t53) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t54) goto b24; else goto b25;
b24: ;
  t55 = l12;
  t56 = necrosis_bootstrap_rite_3(UINT64_C(1), t55);
  l13 = t56;
  l14 = UINT64_C(0);
  t57 = l13;
  t58 = t57 * UINT64_C(2);
  t59 = necrosis_bootstrap_rite_3(UINT64_C(8), t58);
  l15 = t59;
  t60 = l15;
  t61 = necrosis_rt_div_wrapping(t60, UINT64_C(3));
  t62 = l1;
  t63 = t61 == t62;
  if (t63) goto b26; else goto b27;
b25: ;
  goto b14;
b26: ;
  t64 = l15;
  t65 = necrosis_rt_rem(t64, UINT64_C(3));
  l14 = t65;
  goto b28;
b27: ;
  goto b28;
b28: ;
  t66 = l14;
  t67 = t66 == UINT64_C(2);
  if (t67) goto b29; else goto b30;
b29: ;
  t68 = l0;
  t69 = l3;
  necrosis_bootstrap_rite_35(t68, t69);
  goto b31;
b30: ;
  goto b31;
b31: ;
  t70 = l14;
  t71 = t70 == UINT64_C(0);
  if (t71) goto b32; else goto b33;
b32: ;
  t72 = l13;
  t73 = t72 * UINT64_C(2);
  t74 = t73 + UINT64_C(1);
  t75 = necrosis_bootstrap_rite_3(UINT64_C(8), t74);
  t76 = l1;
  t77 = t75 != t76;
  l16 = t77;
  goto b34;
b33: ;
  l16 = 0;
  goto b34;
b34: ;
  t78 = l16;
  if (t78) goto b35; else goto b36;
b35: ;
  t79 = l13;
  t80 = t79 * UINT64_C(2);
  t81 = t80 + UINT64_C(1);
  t82 = l1;
  necrosis_bootstrap_rite_20(UINT64_C(8), t81, t82);
  t83 = l9;
  t84 = l13;
  necrosis_bootstrap_rite_20(UINT64_C(2), t83, t84);
  t85 = l9;
  t86 = t85 + UINT64_C(1);
  l9 = t86;
  goto b37;
b36: ;
  goto b37;
b37: ;
  t87 = l12;
  t88 = t87 + UINT64_C(3);
  t89 = necrosis_bootstrap_rite_3(UINT64_C(1), t88);
  l12 = t89;
  goto b23;
}
static void necrosis_bootstrap_rite_37(uint64_t l0, uint64_t l1, uint64_t l2, uint64_t l3) {
  uint64_t l4;
  uint64_t l5;
  uint64_t l6;
  uint64_t l7;
  uint64_t l8;
  uint64_t l9;
  uint64_t l10;
  uint64_t l11;
  uint64_t l12;
  uint64_t l13;
  uint64_t l14;
  uint64_t l15;
  uint64_t l16;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t t24;
  uint64_t t25;
  uint64_t t26;
  uint64_t t27;
  uint64_t t28;
  uint64_t t29;
  uint64_t t30;
  uint64_t t31;
  uint64_t t32;
  uint64_t t33;
  uint64_t t34;
  uint64_t t35;
  uint64_t t36;
  uint64_t t37;
  uint64_t t38;
  uint64_t t39;
  uint64_t t40;
  uint64_t t41;
  uint64_t t42;
  uint64_t t43;
  uint64_t t44;
  uint64_t t45;
  uint64_t t46;
  uint64_t t47;
  uint64_t t48;
  uint64_t t49;
  uint64_t t50;
  uint64_t t51;
  uint64_t t52;
  uint64_t t53;
  uint64_t t54;
  uint64_t t55;
  uint64_t t56;
  uint64_t t57;
  uint64_t t58;
  uint64_t t59;
  uint64_t t60;
  uint64_t t61;
  uint64_t t62;
  uint64_t t63;
  uint64_t t64;
  uint64_t t65;
  uint64_t t66;
  uint64_t t67;
  uint64_t t68;
  uint64_t t69;
  uint64_t t70;
  uint64_t t71;
  uint64_t t72;
  uint64_t t73;
  uint64_t t74;
  uint64_t t75;
  uint64_t t76;
  uint64_t t77;
  uint64_t t78;
  uint64_t t79;
  uint64_t t80;
  uint64_t t81;
  uint64_t t82;
  uint64_t t83;
  uint64_t t84;
  uint64_t t85;
  uint64_t t86;
  uint64_t t87;
  uint64_t t88;
  uint64_t t89;
  t0 = l2;
  t1 = t0 * UINT64_C(3);
  l4 = t1;
  t2 = l0;
  l5 = t2;
  t3 = UINT64_C(0) - UINT64_C(1);
  l6 = t3;
  l7 = UINT64_C(0);
  l8 = UINT64_C(0);
  l9 = UINT64_C(0);
  t4 = UINT64_C(0) - UINT64_C(1);
  l10 = t4;
  l11 = 0;
  goto b1;
b1: ;
  t5 = l5;
  t6 = necrosis_bootstrap_signed_value(t5) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t6) goto b2; else goto b3;
b2: ;
  t7 = l5;
  t8 = necrosis_bootstrap_rite_3(UINT64_C(7), t7);
  l12 = t8;
  t9 = l12;
  t10 = l6;
  t11 = t9 != t10;
  if (t11) goto b4; else goto b5;
b3: ;
  t57 = l11;
  t58 = !t57;
  if (t58) goto b22; else goto b23;
b4: ;
  t12 = l7;
  t13 = t12 != UINT64_C(0);
  if (t13) goto b6; else goto b7;
b5: ;
  goto b9;
b6: ;
  t14 = l8;
  t15 = t14 * UINT64_C(2);
  t16 = l6;
  necrosis_bootstrap_rite_20(UINT64_C(3), t15, t16);
  t17 = l8;
  t18 = t17 * UINT64_C(2);
  t19 = t18 + UINT64_C(1);
  t20 = l7;
  necrosis_bootstrap_rite_20(UINT64_C(3), t19, t20);
  t21 = l8;
  t22 = t21 + UINT64_C(1);
  l8 = t22;
  l7 = UINT64_C(0);
  goto b8;
b7: ;
  goto b8;
b8: ;
  t23 = l12;
  l6 = t23;
  t24 = l6;
  t25 = t24 * UINT64_C(2);
  t26 = l4;
  necrosis_bootstrap_rite_20(UINT64_C(8), t25, t26);
  goto b9;
b9: ;
  t27 = l5;
  t28 = t27 + UINT64_C(1);
  t29 = necrosis_bootstrap_rite_3(UINT64_C(7), t28);
  l13 = t29;
  t30 = l13;
  t31 = t30 == UINT64_C(3);
  if (t31) goto b10; else goto b11;
b10: ;
  t32 = l5;
  t33 = t32 + UINT64_C(2);
  t34 = necrosis_bootstrap_rite_3(UINT64_C(7), t33);
  l7 = t34;
  goto b21;
b11: ;
  t35 = l13;
  t36 = t35 == UINT64_C(2);
  if (t36) goto b12; else goto b13;
b12: ;
  l11 = 1;
  t37 = l7;
  t38 = t37 != UINT64_C(0);
  if (t38) goto b14; else goto b15;
b13: ;
  t41 = l9;
  t42 = t41 + UINT64_C(1);
  l9 = t42;
  t43 = l6;
  l10 = t43;
  goto b17;
b14: ;
  t39 = l1;
  t40 = l7;
  necrosis_bootstrap_rite_35(t39, t40);
  goto b16;
b15: ;
  goto b16;
b16: ;
  goto b17;
b17: ;
  l7 = UINT64_C(0);
  t44 = l6;
  t45 = t44 * UINT64_C(2);
  t46 = necrosis_bootstrap_rite_3(UINT64_C(8), t45);
  t47 = l4;
  t48 = t46 == t47;
  if (t48) goto b18; else goto b19;
b18: ;
  t49 = l6;
  t50 = t49 * UINT64_C(2);
  t51 = l4;
  t52 = l13;
  t53 = t51 + t52;
  necrosis_bootstrap_rite_20(UINT64_C(8), t50, t53);
  goto b20;
b19: ;
  goto b20;
b20: ;
  goto b21;
b21: ;
  t54 = l5;
  t55 = t54 + UINT64_C(3);
  t56 = necrosis_bootstrap_rite_3(UINT64_C(7), t55);
  l5 = t56;
  goto b1;
b22: ;
  t59 = l3;
  l14 = t59;
  goto b24;
b23: ;
  l14 = 0;
  goto b24;
b24: ;
  t60 = l14;
  if (t60) goto b25; else goto b26;
b25: ;
  return;
b26: ;
  t61 = l11;
  if (t61) goto b28; else goto b27;
b27: ;
  t62 = l9;
  t63 = t62 != UINT64_C(1);
  l15 = t63;
  goto b29;
b28: ;
  l15 = 1;
  goto b29;
b29: ;
  t64 = l15;
  if (t64) goto b30; else goto b31;
b30: ;
  t65 = UINT64_C(0) - UINT64_C(1);
  l10 = t65;
  goto b32;
b31: ;
  goto b32;
b32: ;
  t66 = l7;
  t67 = t66 != UINT64_C(0);
  if (t67) goto b33; else goto b34;
b33: ;
  t68 = l1;
  t69 = l2;
  t70 = l6;
  t71 = l7;
  t72 = l3;
  t73 = l10;
  necrosis_bootstrap_rite_36(t68, t69, t70, t71, t72, t73);
  goto b35;
b34: ;
  goto b35;
b35: ;
  t74 = l8;
  l16 = UINT64_C(0);
  goto b36;
b36: ;
  t75 = l16;
  t76 = necrosis_bootstrap_signed_value(t75) < necrosis_bootstrap_signed_value(t74);
  if (t76) goto b37; else goto b38;
b37: ;
  t77 = l1;
  t78 = l2;
  t79 = l16;
  t80 = t79 * UINT64_C(2);
  t81 = necrosis_bootstrap_rite_3(UINT64_C(3), t80);
  t82 = l16;
  t83 = t82 * UINT64_C(2);
  t84 = t83 + UINT64_C(1);
  t85 = necrosis_bootstrap_rite_3(UINT64_C(3), t84);
  t86 = l3;
  t87 = l10;
  necrosis_bootstrap_rite_36(t77, t78, t81, t85, t86, t87);
  t88 = l16;
  t89 = t88 + UINT64_C(1);
  l16 = t89;
  goto b36;
b38: ;
  return;
}
static void necrosis_bootstrap_rite_38(uint64_t l0) {
  uint64_t l1;
  uint64_t l2;
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t l6;
  uint64_t l7;
  uint64_t l8;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t t24;
  uint64_t t25;
  uint64_t t26;
  uint64_t t27;
  uint64_t t28;
  uint64_t t29;
  uint64_t t30;
  uint64_t t31;
  uint64_t t32;
  uint64_t t33;
  uint64_t t34;
  uint64_t t35;
  uint64_t t36;
  uint64_t t37;
  uint64_t t38;
  uint64_t t39;
  uint64_t t40;
  uint64_t t41;
  uint64_t t42;
  uint64_t t43;
  uint64_t t44;
  uint64_t t45;
  uint64_t t46;
  t0 = necrosis_bootstrap_rite_2(UINT64_C(6));
  l1 = t0;
  t1 = necrosis_bootstrap_rite_2(UINT64_C(9));
  l2 = t1;
  t2 = l1;
  t3 = t2 == UINT64_C(0);
  if (t3) goto b1; else goto b2;
b1: ;
  t4 = l2;
  t5 = t4 == UINT64_C(0);
  l3 = t5;
  goto b3;
b2: ;
  l3 = 0;
  goto b3;
b3: ;
  t6 = l3;
  if (t6) goto b4; else goto b5;
b4: ;
  return;
b5: ;
  t7 = necrosis_bootstrap_rite_2(UINT64_C(0));
  t8 = necrosis_rt_div_wrapping(t7, UINT64_C(4));
  t9 = t8 * UINT64_C(2);
  l4 = UINT64_C(0);
  goto b6;
b6: ;
  t10 = l4;
  t11 = necrosis_bootstrap_signed_value(t10) < necrosis_bootstrap_signed_value(t9);
  if (t11) goto b7; else goto b8;
b7: ;
  necrosis_bootstrap_rite_21(UINT64_C(8), UINT64_C(0));
  t12 = l4;
  t13 = t12 + UINT64_C(1);
  l4 = t13;
  goto b6;
b8: ;
  t14 = l1;
  l5 = UINT64_C(0);
  goto b9;
b9: ;
  t15 = l5;
  t16 = necrosis_bootstrap_signed_value(t15) < necrosis_bootstrap_signed_value(t14);
  if (t16) goto b10; else goto b11;
b10: ;
  t17 = l5;
  t18 = necrosis_bootstrap_rite_3(UINT64_C(6), t17);
  l6 = t18;
  t19 = l6;
  t20 = necrosis_bootstrap_signed_value(t19) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t20) goto b12; else goto b13;
b11: ;
  t30 = l2;
  l7 = UINT64_C(0);
  goto b15;
b12: ;
  t21 = l6;
  t22 = l5;
  t23 = l5;
  t24 = t23 + UINT64_C(1);
  t25 = l5;
  t26 = l0;
  t27 = necrosis_bootstrap_signed_value(t25) < necrosis_bootstrap_signed_value(t26);
  necrosis_bootstrap_rite_37(t21, t22, t24, t27);
  goto b14;
b13: ;
  goto b14;
b14: ;
  t28 = l5;
  t29 = t28 + UINT64_C(1);
  l5 = t29;
  goto b9;
b15: ;
  t31 = l7;
  t32 = necrosis_bootstrap_signed_value(t31) < necrosis_bootstrap_signed_value(t30);
  if (t32) goto b16; else goto b17;
b16: ;
  t33 = l7;
  t34 = necrosis_bootstrap_rite_3(UINT64_C(9), t33);
  l8 = t34;
  t35 = l8;
  t36 = necrosis_bootstrap_signed_value(t35) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t36) goto b18; else goto b19;
b17: ;
  return;
b18: ;
  t37 = l8;
  t38 = UINT64_C(0) - UINT64_C(1);
  t39 = l7;
  t40 = t38 - t39;
  t41 = l1;
  t42 = l7;
  t43 = t41 + t42;
  t44 = t43 + UINT64_C(1);
  necrosis_bootstrap_rite_37(t37, t40, t44, 0);
  goto b20;
b19: ;
  goto b20;
b20: ;
  t45 = l7;
  t46 = t45 + UINT64_C(1);
  l7 = t46;
  goto b15;
}
static void necrosis_bootstrap_rite_39(void) {
  uint64_t l0;
  uint64_t l1;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  l0 = UINT64_C(0);
  goto b1;
b1: ;
  t0 = l0;
  t1 = necrosis_bootstrap_rite_2(UINT64_C(1));
  t2 = necrosis_bootstrap_signed_value(t0) < necrosis_bootstrap_signed_value(t1);
  if (t2) goto b2; else goto b3;
b2: ;
  t3 = l0;
  t4 = t3 + UINT64_C(1);
  t5 = necrosis_bootstrap_rite_3(UINT64_C(1), t4);
  l1 = t5;
  t6 = l0;
  t7 = t6 + UINT64_C(3);
  t8 = l1;
  t9 = t8 * UINT64_C(4);
  t10 = t9 + UINT64_C(1);
  t11 = necrosis_bootstrap_rite_3(UINT64_C(0), t10);
  necrosis_bootstrap_rite_20(UINT64_C(1), t7, t11);
  t12 = l1;
  t13 = t12 * UINT64_C(4);
  t14 = t13 + UINT64_C(1);
  t15 = l0;
  necrosis_bootstrap_rite_20(UINT64_C(0), t14, t15);
  t16 = l0;
  t17 = t16 + UINT64_C(4);
  l0 = t17;
  goto b1;
b3: ;
  return;
}
static void necrosis_bootstrap_rite_40(uint64_t l0) {
  uint64_t l1;
  uint64_t l2;
  uint64_t l3;
  uint64_t l4;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t t24;
  uint64_t t25;
  uint64_t t26;
  uint64_t t27;
  uint64_t t28;
  uint64_t t29;
  uint64_t t30;
  uint64_t t31;
  uint64_t t32;
  uint64_t t33;
  uint64_t t34;
  uint64_t t35;
  uint64_t t36;
  uint64_t t37;
  uint64_t t38;
  uint64_t t39;
  uint64_t t40;
  uint64_t t41;
  uint64_t t42;
  uint64_t t43;
  void * t44;
  void * t45;
  uint64_t t46;
  void * t47;
  void * t48;
  void * t49;
  l1 = UINT64_C(1);
  necrosis_bootstrap_rite_20(UINT64_C(2), UINT64_C(0), UINT64_C(0));
  t0 = UINT64_C(0) - UINT64_C(2);
  necrosis_bootstrap_rite_20(UINT64_C(0), UINT64_C(2), t0);
  goto b1;
b1: ;
  t1 = l1;
  t2 = necrosis_bootstrap_signed_value(t1) > necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t2) goto b2; else goto b3;
b2: ;
  t3 = l1;
  t4 = t3 - UINT64_C(1);
  t5 = necrosis_bootstrap_rite_3(UINT64_C(2), t4);
  l2 = t5;
  t6 = l2;
  t7 = t6 * UINT64_C(4);
  t8 = necrosis_bootstrap_rite_3(UINT64_C(0), t7);
  l3 = t8;
  t9 = l3;
  t10 = necrosis_bootstrap_signed_value(t9) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t10) goto b4; else goto b5;
b3: ;
  t40 = necrosis_bootstrap_rite_2(UINT64_C(3));
  t41 = necrosis_bootstrap_rite_2(UINT64_C(0));
  t42 = necrosis_rt_div_wrapping(t41, UINT64_C(4));
  t43 = t40 != t42;
  if (t43) goto b10; else goto b11;
b4: ;
  t11 = l2;
  t12 = t11 * UINT64_C(4);
  t13 = t12 + UINT64_C(2);
  t14 = necrosis_bootstrap_rite_2(UINT64_C(3));
  necrosis_bootstrap_rite_20(UINT64_C(0), t13, t14);
  t15 = l2;
  necrosis_bootstrap_rite_21(UINT64_C(3), t15);
  t16 = l1;
  t17 = t16 - UINT64_C(1);
  l1 = t17;
  goto b9;
b5: ;
  t18 = l2;
  t19 = t18 * UINT64_C(4);
  t20 = l3;
  t21 = t20 + UINT64_C(2);
  t22 = necrosis_bootstrap_rite_3(UINT64_C(1), t21);
  necrosis_bootstrap_rite_20(UINT64_C(0), t19, t22);
  t23 = l3;
  t24 = t23 + UINT64_C(1);
  t25 = necrosis_bootstrap_rite_3(UINT64_C(1), t24);
  l4 = t25;
  t26 = l4;
  t27 = t26 * UINT64_C(4);
  t28 = t27 + UINT64_C(2);
  t29 = necrosis_bootstrap_rite_3(UINT64_C(0), t28);
  t30 = UINT64_C(0) - UINT64_C(1);
  t31 = t29 == t30;
  if (t31) goto b6; else goto b7;
b6: ;
  t32 = l4;
  t33 = t32 * UINT64_C(4);
  t34 = t33 + UINT64_C(2);
  t35 = UINT64_C(0) - UINT64_C(2);
  necrosis_bootstrap_rite_20(UINT64_C(0), t34, t35);
  t36 = l1;
  t37 = l4;
  necrosis_bootstrap_rite_20(UINT64_C(2), t36, t37);
  t38 = l1;
  t39 = t38 + UINT64_C(1);
  l1 = t39;
  goto b8;
b7: ;
  goto b8;
b8: ;
  goto b9;
b9: ;
  goto b1;
b10: ;
  t44 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t45 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t44, (uintptr_t)t45);
  t46 = l0;
  t47 = necrosis_bootstrap_hold(necrosis_rt_display_int(t46));
  necrosis_rt_vec_push_bits(t44, (uintptr_t)t47);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[20]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 19,
      "\072\040\165\156\162\145\141\143\150\141\142\154\145\040\142\154\157\143\153"};
    t48 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t44, (uintptr_t)t48);
  t49 = necrosis_bootstrap_hold(necrosis_rt_format_join(t44));
  necrosis_rt_release(t44);
  necrosis_rt_panic(t49);
b11: ;
  return;
}
static uint64_t necrosis_bootstrap_rite_41(uint64_t l0, uint64_t l1) {
  uint64_t l2;
  uint64_t l3;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  t0 = l0;
  l2 = t0;
  t1 = l1;
  l3 = t1;
  goto b1;
b1: ;
  t2 = l2;
  t3 = l3;
  t4 = t2 != t3;
  if (t4) goto b2; else goto b3;
b2: ;
  t5 = l2;
  t6 = t5 * UINT64_C(4);
  t7 = t6 + UINT64_C(2);
  t8 = necrosis_bootstrap_rite_3(UINT64_C(0), t7);
  t9 = l3;
  t10 = t9 * UINT64_C(4);
  t11 = t10 + UINT64_C(2);
  t12 = necrosis_bootstrap_rite_3(UINT64_C(0), t11);
  t13 = necrosis_bootstrap_signed_value(t8) < necrosis_bootstrap_signed_value(t12);
  if (t13) goto b4; else goto b5;
b3: ;
  t22 = l2;
  return t22;
b4: ;
  t14 = l2;
  t15 = t14 * UINT64_C(4);
  t16 = t15 + UINT64_C(3);
  t17 = necrosis_bootstrap_rite_3(UINT64_C(0), t16);
  l2 = t17;
  goto b6;
b5: ;
  t18 = l3;
  t19 = t18 * UINT64_C(4);
  t20 = t19 + UINT64_C(3);
  t21 = necrosis_bootstrap_rite_3(UINT64_C(0), t20);
  l3 = t21;
  goto b6;
b6: ;
  goto b1;
}
static void necrosis_bootstrap_rite_42(void) {
  uint64_t l0;
  uint64_t l1;
  uint64_t l2;
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t l6;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t t24;
  uint64_t t25;
  uint64_t t26;
  uint64_t t27;
  uint64_t t28;
  uint64_t t29;
  uint64_t t30;
  uint64_t t31;
  uint64_t t32;
  uint64_t t33;
  uint64_t t34;
  uint64_t t35;
  uint64_t t36;
  uint64_t t37;
  uint64_t t38;
  uint64_t t39;
  uint64_t t40;
  uint64_t t41;
  uint64_t t42;
  uint64_t t43;
  uint64_t t44;
  necrosis_bootstrap_rite_20(UINT64_C(0), UINT64_C(3), UINT64_C(0));
  l0 = 1;
  goto b1;
b1: ;
  t0 = l0;
  if (t0) goto b2; else goto b3;
b2: ;
  l0 = 0;
  t1 = necrosis_bootstrap_rite_2(UINT64_C(3));
  t2 = t1 - UINT64_C(2);
  l1 = t2;
  goto b4;
b3: ;
  return;
b4: ;
  t3 = l1;
  t4 = necrosis_bootstrap_signed_value(t3) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t4) goto b5; else goto b6;
b5: ;
  t5 = l1;
  t6 = necrosis_bootstrap_rite_3(UINT64_C(3), t5);
  l2 = t6;
  t7 = l2;
  t8 = t7 * UINT64_C(4);
  t9 = t8 + UINT64_C(1);
  t10 = necrosis_bootstrap_rite_3(UINT64_C(0), t9);
  l3 = t10;
  t11 = UINT64_C(0) - UINT64_C(1);
  l4 = t11;
  goto b7;
b6: ;
  goto b1;
b7: ;
  t12 = l3;
  t13 = necrosis_bootstrap_signed_value(t12) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t13) goto b8; else goto b9;
b8: ;
  t14 = l3;
  t15 = necrosis_bootstrap_rite_3(UINT64_C(1), t14);
  l5 = t15;
  t16 = l5;
  t17 = t16 * UINT64_C(4);
  t18 = t17 + UINT64_C(3);
  t19 = necrosis_bootstrap_rite_3(UINT64_C(0), t18);
  t20 = necrosis_bootstrap_signed_value(t19) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t20) goto b10; else goto b11;
b9: ;
  t30 = l4;
  t31 = necrosis_bootstrap_signed_value(t30) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t31) goto b16; else goto b17;
b10: ;
  t21 = l4;
  t22 = necrosis_bootstrap_signed_value(t21) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t22) goto b12; else goto b13;
b11: ;
  goto b15;
b12: ;
  t23 = l5;
  l4 = t23;
  goto b14;
b13: ;
  t24 = l4;
  t25 = l5;
  t26 = necrosis_bootstrap_rite_41(t24, t25);
  l4 = t26;
  goto b14;
b14: ;
  goto b15;
b15: ;
  t27 = l3;
  t28 = t27 + UINT64_C(3);
  t29 = necrosis_bootstrap_rite_3(UINT64_C(1), t28);
  l3 = t29;
  goto b7;
b16: ;
  t32 = l4;
  t33 = l2;
  t34 = t33 * UINT64_C(4);
  t35 = t34 + UINT64_C(3);
  t36 = necrosis_bootstrap_rite_3(UINT64_C(0), t35);
  t37 = t32 != t36;
  l6 = t37;
  goto b18;
b17: ;
  l6 = 0;
  goto b18;
b18: ;
  t38 = l6;
  if (t38) goto b19; else goto b20;
b19: ;
  t39 = l2;
  t40 = t39 * UINT64_C(4);
  t41 = t40 + UINT64_C(3);
  t42 = l4;
  necrosis_bootstrap_rite_20(UINT64_C(0), t41, t42);
  l0 = 1;
  goto b21;
b20: ;
  goto b21;
b21: ;
  t43 = l1;
  t44 = t43 - UINT64_C(1);
  l1 = t44;
  goto b4;
}
static void necrosis_bootstrap_rite_43(void) {
  uint64_t l0;
  uint64_t l1;
  uint64_t l2;
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t l6;
  uint64_t l7;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t t24;
  uint64_t t25;
  uint64_t t26;
  uint64_t t27;
  uint64_t t28;
  uint64_t t29;
  uint64_t t30;
  uint64_t t31;
  uint64_t t32;
  uint64_t t33;
  uint64_t t34;
  uint64_t t35;
  uint64_t t36;
  uint64_t t37;
  uint64_t t38;
  uint64_t t39;
  uint64_t t40;
  uint64_t t41;
  uint64_t t42;
  uint64_t t43;
  uint64_t t44;
  uint64_t t45;
  uint64_t t46;
  uint64_t t47;
  uint64_t t48;
  uint64_t t49;
  uint64_t t50;
  uint64_t t51;
  uint64_t t52;
  uint64_t t53;
  uint64_t t54;
  uint64_t t55;
  t0 = necrosis_bootstrap_rite_2(UINT64_C(0));
  t1 = necrosis_rt_div_wrapping(t0, UINT64_C(4));
  l0 = t1;
  t2 = l0;
  l1 = UINT64_C(0);
  goto b1;
b1: ;
  t3 = l1;
  t4 = necrosis_bootstrap_signed_value(t3) < necrosis_bootstrap_signed_value(t2);
  if (t4) goto b2; else goto b3;
b2: ;
  t5 = l1;
  t6 = t5 * UINT64_C(4);
  t7 = UINT64_C(0) - UINT64_C(1);
  necrosis_bootstrap_rite_20(UINT64_C(0), t6, t7);
  t8 = l1;
  t9 = t8 + UINT64_C(1);
  l1 = t9;
  goto b1;
b3: ;
  t10 = l0;
  l2 = UINT64_C(1);
  goto b4;
b4: ;
  t11 = l2;
  t12 = necrosis_bootstrap_signed_value(t11) < necrosis_bootstrap_signed_value(t10);
  if (t12) goto b5; else goto b6;
b5: ;
  t13 = l2;
  t14 = t13 * UINT64_C(4);
  t15 = t14 + UINT64_C(3);
  t16 = necrosis_bootstrap_rite_3(UINT64_C(0), t15);
  l3 = t16;
  t17 = l2;
  t18 = l3;
  t19 = t18 * UINT64_C(4);
  t20 = necrosis_bootstrap_rite_3(UINT64_C(0), t19);
  necrosis_bootstrap_rite_20(UINT64_C(3), t17, t20);
  t21 = l3;
  t22 = t21 * UINT64_C(4);
  t23 = l2;
  necrosis_bootstrap_rite_20(UINT64_C(0), t22, t23);
  t24 = l2;
  t25 = t24 + UINT64_C(1);
  l2 = t25;
  goto b4;
b6: ;
  l4 = UINT64_C(1);
  l5 = UINT64_C(1);
  necrosis_bootstrap_rite_20(UINT64_C(2), UINT64_C(0), UINT64_C(0));
  necrosis_bootstrap_rite_20(UINT64_C(0), UINT64_C(2), UINT64_C(0));
  goto b7;
b7: ;
  t26 = l4;
  t27 = necrosis_bootstrap_signed_value(t26) > necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t27) goto b8; else goto b9;
b8: ;
  t28 = l4;
  t29 = t28 - UINT64_C(1);
  t30 = necrosis_bootstrap_rite_3(UINT64_C(2), t29);
  l6 = t30;
  t31 = l6;
  t32 = t31 * UINT64_C(4);
  t33 = necrosis_bootstrap_rite_3(UINT64_C(0), t32);
  l7 = t33;
  t34 = l7;
  t35 = necrosis_bootstrap_signed_value(t34) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t35) goto b10; else goto b11;
b9: ;
  return;
b10: ;
  t36 = l6;
  t37 = t36 * UINT64_C(4);
  t38 = t37 + UINT64_C(3);
  t39 = l5;
  necrosis_bootstrap_rite_20(UINT64_C(0), t38, t39);
  t40 = l4;
  t41 = t40 - UINT64_C(1);
  l4 = t41;
  goto b12;
b11: ;
  t42 = l6;
  t43 = t42 * UINT64_C(4);
  t44 = l7;
  t45 = necrosis_bootstrap_rite_3(UINT64_C(3), t44);
  necrosis_bootstrap_rite_20(UINT64_C(0), t43, t45);
  t46 = l7;
  t47 = t46 * UINT64_C(4);
  t48 = t47 + UINT64_C(2);
  t49 = l5;
  necrosis_bootstrap_rite_20(UINT64_C(0), t48, t49);
  t50 = l5;
  t51 = t50 + UINT64_C(1);
  l5 = t51;
  t52 = l4;
  t53 = l7;
  necrosis_bootstrap_rite_20(UINT64_C(2), t52, t53);
  t54 = l4;
  t55 = t54 + UINT64_C(1);
  l4 = t55;
  goto b12;
b12: ;
  goto b7;
}
static void necrosis_bootstrap_rite_50(uint64_t l0, uint64_t l1) {
  uint64_t l2;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  t0 = necrosis_bootstrap_rite_2(UINT64_C(14));
  l2 = t0;
  t1 = l1;
  necrosis_bootstrap_rite_21(UINT64_C(14), t1);
  t2 = l0;
  t3 = necrosis_bootstrap_rite_3(UINT64_C(13), t2);
  necrosis_bootstrap_rite_21(UINT64_C(14), t3);
  t4 = l0;
  t5 = l2;
  necrosis_bootstrap_rite_20(UINT64_C(13), t4, t5);
  return;
}
static void necrosis_bootstrap_rite_51(uint64_t l0) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  goto b1;
b1: ;
  t0 = necrosis_bootstrap_rite_2(UINT64_C(13));
  t1 = l0;
  t2 = necrosis_bootstrap_signed_value(t0) <= necrosis_bootstrap_signed_value(t1);
  if (t2) goto b2; else goto b3;
b2: ;
  t3 = UINT64_C(0) - UINT64_C(1);
  necrosis_bootstrap_rite_21(UINT64_C(13), t3);
  goto b1;
b3: ;
  return;
}
static void necrosis_bootstrap_rite_52(uint64_t l0) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  t0 = l0;
  t1 = t0 + UINT64_C(1);
  necrosis_bootstrap_rite_51(t1);
  t2 = l0;
  t3 = t2 + UINT64_C(1);
  necrosis_bootstrap_rite_50(t3, UINT64_C(0));
  return;
}
static void necrosis_bootstrap_rite_53(uint64_t l0, uint64_t l1) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  t0 = l0;
  t1 = t0 + UINT64_C(1);
  necrosis_bootstrap_rite_51(t1);
  t2 = l1;
  t3 = t2 + UINT64_C(1);
  necrosis_bootstrap_rite_51(t3);
  t4 = l0;
  t5 = t4 + UINT64_C(1);
  t6 = l1;
  t7 = t6 + UINT64_C(1);
  necrosis_bootstrap_rite_50(t5, t7);
  return;
}
static void necrosis_bootstrap_rite_54(uint64_t l0, uint64_t l1) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  t0 = l0;
  t1 = t0 + UINT64_C(1);
  necrosis_bootstrap_rite_51(t1);
  t2 = l0;
  t3 = t2 + UINT64_C(1);
  necrosis_bootstrap_rite_21(UINT64_C(15), t3);
  t4 = l1;
  necrosis_bootstrap_rite_21(UINT64_C(15), t4);
  return;
}
static void necrosis_bootstrap_rite_55(uint64_t l0, uint64_t l1, uint64_t l2) {
  uint64_t l3;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  goto b1;
b1: ;
  t0 = necrosis_bootstrap_rite_2(UINT64_C(10));
  t1 = l0;
  t2 = necrosis_bootstrap_signed_value(t0) <= necrosis_bootstrap_signed_value(t1);
  if (t2) goto b2; else goto b3;
b2: ;
  t3 = UINT64_C(0) - UINT64_C(1);
  necrosis_bootstrap_rite_21(UINT64_C(10), t3);
  goto b1;
b3: ;
  t4 = l1;
  t5 = t4 + UINT64_C(1);
  necrosis_bootstrap_rite_51(t5);
  t6 = necrosis_bootstrap_rite_2(UINT64_C(11));
  l3 = t6;
  t7 = necrosis_bootstrap_rite_24();
  necrosis_bootstrap_rite_21(UINT64_C(11), t7);
  t8 = l2;
  if (t8) goto b4; else goto b5;
b4: ;
  t9 = UINT64_C(0) - UINT64_C(1);
  t10 = l1;
  t11 = t9 - t10;
  necrosis_bootstrap_rite_21(UINT64_C(11), t11);
  goto b6;
b5: ;
  t12 = l1;
  necrosis_bootstrap_rite_21(UINT64_C(11), t12);
  goto b6;
b6: ;
  t13 = l0;
  t14 = necrosis_bootstrap_rite_3(UINT64_C(10), t13);
  necrosis_bootstrap_rite_21(UINT64_C(11), t14);
  t15 = l0;
  t16 = l3;
  necrosis_bootstrap_rite_20(UINT64_C(10), t15, t16);
  return;
}
static void necrosis_bootstrap_rite_56(uint64_t l0, uint64_t l1) {
  uint64_t l2;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  t0 = l0;
  t1 = t0 * UINT64_C(3);
  l2 = t1;
  t2 = l2;
  t3 = necrosis_bootstrap_rite_3(UINT64_C(12), t2);
  t4 = l1;
  t5 = t3 != t4;
  if (t5) goto b1; else goto b2;
b1: ;
  t6 = l2;
  t7 = l1;
  necrosis_bootstrap_rite_20(UINT64_C(12), t6, t7);
  t8 = l2;
  t9 = t8 + UINT64_C(1);
  t10 = UINT64_C(0) - UINT64_C(1);
  necrosis_bootstrap_rite_20(UINT64_C(12), t9, t10);
  t11 = l2;
  t12 = t11 + UINT64_C(2);
  t13 = UINT64_C(0) - UINT64_C(1);
  necrosis_bootstrap_rite_20(UINT64_C(12), t12, t13);
  goto b3;
b2: ;
  goto b3;
b3: ;
  return;
}
static uint64_t necrosis_bootstrap_rite_57(uint64_t l0, uint64_t * l1) {
  uint64_t l2;
  uint64_t l3;
  uint64_t l4;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t * t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t * t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t * t18;
  uint64_t t19;
  t0 = l0;
  t1 = t0 * UINT64_C(3);
  t2 = t1 + UINT64_C(2);
  l2 = t2;
  t3 = l2;
  t4 = necrosis_bootstrap_rite_3(UINT64_C(12), t3);
  l3 = t4;
  t5 = l3;
  t6 = necrosis_bootstrap_signed_value(t5) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t6) goto b1; else goto b2;
b1: ;
  t7 = l3;
  return t7;
b2: ;
  t8 = necrosis_bootstrap_rite_2(UINT64_C(13));
  l4 = t8;
  t9 = UINT64_C(0) - UINT64_C(1);
  necrosis_bootstrap_rite_21(UINT64_C(13), t9);
  t10 = l2;
  t11 = l4;
  necrosis_bootstrap_rite_20(UINT64_C(12), t10, t11);
  t12 = l1;
  t13 = *t12;
  t14 = l0;
  necrosis_bootstrap_rite_20(UINT64_C(2), t13, t14);
  t15 = l1;
  t16 = *t15;
  t17 = t16 + UINT64_C(1);
  t18 = l1;
  *t18 = t17;
  t19 = l4;
  return t19;
}
static void necrosis_bootstrap_rite_58(uint64_t l0, uint64_t l1, uint64_t l2) {
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t l6;
  uint64_t l7;
  uint64_t l8;
  uint64_t l9;
  uint64_t l10;
  uint64_t l11;
  uint64_t l12;
  uint64_t l13;
  uint64_t l14;
  uint64_t l15;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t * t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t t24;
  uint64_t t25;
  uint64_t t26;
  uint64_t t27;
  uint64_t t28;
  uint64_t t29;
  uint64_t t30;
  uint64_t t31;
  uint64_t t32;
  uint64_t t33;
  uint64_t t34;
  uint64_t t35;
  uint64_t t36;
  uint64_t t37;
  uint64_t t38;
  uint64_t t39;
  uint64_t t40;
  uint64_t t41;
  uint64_t t42;
  uint64_t t43;
  uint64_t t44;
  uint64_t t45;
  uint64_t t46;
  uint64_t t47;
  uint64_t t48;
  uint64_t t49;
  uint64_t t50;
  uint64_t t51;
  uint64_t t52;
  uint64_t t53;
  uint64_t t54;
  uint64_t t55;
  uint64_t * t56;
  uint64_t t57;
  uint64_t t58;
  uint64_t t59;
  uint64_t t60;
  uint64_t t61;
  uint64_t t62;
  uint64_t t63;
  uint64_t t64;
  uint64_t t65;
  uint64_t t66;
  uint64_t t67;
  uint64_t t68;
  uint64_t t69;
  uint64_t t70;
  uint64_t t71;
  uint64_t t72;
  uint64_t t73;
  uint64_t t74;
  uint64_t t75;
  uint64_t t76;
  uint64_t t77;
  uint64_t t78;
  uint64_t t79;
  uint64_t t80;
  uint64_t t81;
  uint64_t t82;
  uint64_t t83;
  uint64_t t84;
  uint64_t t85;
  uint64_t t86;
  uint64_t t87;
  uint64_t t88;
  uint64_t t89;
  uint64_t t90;
  uint64_t t91;
  uint64_t t92;
  uint64_t t93;
  uint64_t t94;
  uint64_t t95;
  uint64_t * t96;
  uint64_t t97;
  uint64_t t98;
  uint64_t t99;
  uint64_t t100;
  uint64_t t101;
  uint64_t t102;
  t0 = l0;
  l3 = t0;
  t1 = UINT64_C(0) - UINT64_C(1);
  l4 = t1;
  t2 = UINT64_C(0) - UINT64_C(1);
  l5 = t2;
  l6 = UINT64_C(0);
  goto b1;
b1: ;
  t3 = l3;
  t4 = necrosis_bootstrap_signed_value(t3) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t4) goto b2; else goto b3;
b2: ;
  t5 = l3;
  t6 = necrosis_bootstrap_rite_3(UINT64_C(11), t5);
  l7 = t6;
  t7 = l7;
  t8 = l4;
  t9 = t7 != t8;
  if (t9) goto b4; else goto b5;
b3: ;
  t52 = l5;
  t53 = necrosis_bootstrap_signed_value(t52) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t53) goto b22; else goto b23;
b4: ;
  t10 = l5;
  t11 = necrosis_bootstrap_signed_value(t10) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t11) goto b6; else goto b7;
b5: ;
  goto b9;
b6: ;
  t12 = l5;
  t13 = l4;
  t14 = &l6;
  t15 = necrosis_bootstrap_rite_57(t13, t14);
  necrosis_bootstrap_rite_50(t12, t15);
  t16 = UINT64_C(0) - UINT64_C(1);
  l5 = t16;
  goto b8;
b7: ;
  goto b8;
b8: ;
  t17 = l7;
  l4 = t17;
  t18 = l4;
  t19 = l1;
  t20 = t19 + UINT64_C(1);
  necrosis_bootstrap_rite_56(t18, t20);
  goto b9;
b9: ;
  t21 = l3;
  t22 = t21 + UINT64_C(1);
  t23 = necrosis_bootstrap_rite_3(UINT64_C(11), t22);
  l8 = t23;
  t24 = l8;
  t25 = necrosis_bootstrap_signed_value(t24) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t25) goto b10; else goto b11;
b10: ;
  t26 = l5;
  t27 = necrosis_bootstrap_signed_value(t26) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t27) goto b12; else goto b13;
b11: ;
  t33 = l8;
  t34 = UINT64_C(0) - t33;
  l9 = t34;
  t35 = l4;
  t36 = t35 * UINT64_C(3);
  t37 = t36 + UINT64_C(1);
  t38 = necrosis_bootstrap_rite_3(UINT64_C(12), t37);
  t39 = necrosis_bootstrap_signed_value(t38) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t39) goto b15; else goto b16;
b12: ;
  t28 = l8;
  t29 = t28 + UINT64_C(1);
  l5 = t29;
  goto b14;
b13: ;
  t30 = l8;
  t31 = t30 + UINT64_C(1);
  t32 = l5;
  necrosis_bootstrap_rite_50(t31, t32);
  goto b14;
b14: ;
  goto b21;
b15: ;
  t40 = l4;
  t41 = t40 * UINT64_C(3);
  t42 = t41 + UINT64_C(1);
  t43 = l9;
  necrosis_bootstrap_rite_20(UINT64_C(12), t42, t43);
  goto b17;
b16: ;
  goto b17;
b17: ;
  t44 = l5;
  t45 = necrosis_bootstrap_signed_value(t44) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t45) goto b18; else goto b19;
b18: ;
  t46 = l5;
  t47 = l9;
  necrosis_bootstrap_rite_50(t46, t47);
  t48 = UINT64_C(0) - UINT64_C(1);
  l5 = t48;
  goto b20;
b19: ;
  goto b20;
b20: ;
  goto b21;
b21: ;
  t49 = l3;
  t50 = t49 + UINT64_C(2);
  t51 = necrosis_bootstrap_rite_3(UINT64_C(11), t50);
  l3 = t51;
  goto b1;
b22: ;
  t54 = l5;
  t55 = l4;
  t56 = &l6;
  t57 = necrosis_bootstrap_rite_57(t55, t56);
  necrosis_bootstrap_rite_50(t54, t57);
  goto b24;
b23: ;
  goto b24;
b24: ;
  goto b25;
b25: ;
  t58 = l6;
  t59 = necrosis_bootstrap_signed_value(t58) > necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t59) goto b26; else goto b27;
b26: ;
  t60 = l6;
  t61 = t60 - UINT64_C(1);
  l6 = t61;
  t62 = l6;
  t63 = necrosis_bootstrap_rite_3(UINT64_C(2), t62);
  l10 = t63;
  t64 = l10;
  t65 = t64 * UINT64_C(3);
  t66 = t65 + UINT64_C(2);
  t67 = necrosis_bootstrap_rite_3(UINT64_C(12), t66);
  l11 = t67;
  t68 = l10;
  t69 = t68 == UINT64_C(0);
  if (t69) goto b28; else goto b29;
b27: ;
  return;
b28: ;
  t70 = l1;
  t71 = l2;
  t72 = necrosis_bootstrap_signed_value(t70) < necrosis_bootstrap_signed_value(t71);
  l12 = t72;
  goto b30;
b29: ;
  l12 = 0;
  goto b30;
b30: ;
  t73 = l12;
  if (t73) goto b31; else goto b32;
b31: ;
  t74 = l11;
  t75 = UINT64_C(0) - UINT64_C(1);
  t76 = l1;
  t77 = t75 - t76;
  necrosis_bootstrap_rite_50(t74, t77);
  goto b33;
b32: ;
  goto b33;
b33: ;
  t78 = l10;
  t79 = t78 * UINT64_C(4);
  t80 = t79 + UINT64_C(1);
  t81 = necrosis_bootstrap_rite_3(UINT64_C(0), t80);
  l13 = t81;
  goto b34;
b34: ;
  t82 = l13;
  t83 = necrosis_bootstrap_signed_value(t82) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t83) goto b35; else goto b36;
b35: ;
  t84 = l13;
  t85 = necrosis_bootstrap_rite_3(UINT64_C(1), t84);
  l14 = t85;
  t86 = l14;
  t87 = l1;
  t88 = t87 + UINT64_C(1);
  necrosis_bootstrap_rite_56(t86, t88);
  t89 = l14;
  t90 = t89 * UINT64_C(3);
  t91 = t90 + UINT64_C(1);
  t92 = necrosis_bootstrap_rite_3(UINT64_C(12), t91);
  l15 = t92;
  t93 = l15;
  t94 = necrosis_bootstrap_signed_value(t93) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t94) goto b37; else goto b38;
b36: ;
  goto b25;
b37: ;
  t95 = l14;
  t96 = &l6;
  t97 = necrosis_bootstrap_rite_57(t95, t96);
  l15 = t97;
  goto b39;
b38: ;
  goto b39;
b39: ;
  t98 = l11;
  t99 = l15;
  necrosis_bootstrap_rite_50(t98, t99);
  t100 = l13;
  t101 = t100 + UINT64_C(3);
  t102 = necrosis_bootstrap_rite_3(UINT64_C(1), t101);
  l13 = t102;
  goto b34;
}
static void necrosis_bootstrap_rite_66(uint64_t l0, uint64_t l1) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  t0 = l0;
  t1 = t0 + UINT64_C(1);
  necrosis_bootstrap_rite_51(t1);
  t2 = l1;
  if (t2) goto b1; else goto b2;
b1: ;
  t3 = l0;
  t4 = t3 + UINT64_C(1);
  necrosis_bootstrap_rite_50(t4, UINT64_C(18446744069414584319));
  goto b3;
b2: ;
  t5 = l0;
  t6 = t5 + UINT64_C(1);
  necrosis_bootstrap_rite_50(t6, UINT64_C(18446744069414584318));
  goto b3;
b3: ;
  return;
}
static void necrosis_bootstrap_rite_67(uint64_t l0, uint64_t l1) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  t0 = l0;
  t1 = t0 + UINT64_C(1);
  necrosis_bootstrap_rite_51(t1);
  t2 = l0;
  t3 = t2 + UINT64_C(1);
  necrosis_bootstrap_rite_21(UINT64_C(16), t3);
  t4 = l1;
  necrosis_bootstrap_rite_21(UINT64_C(16), t4);
  return;
}
static void necrosis_bootstrap_rite_68(uint64_t l0, uint64_t l1, uint64_t * l2) {
  uint64_t l3;
  uint64_t l4;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t * t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t * t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t * t23;
  t0 = l0;
  t1 = t0 * UINT64_C(2);
  l3 = t1;
  t2 = l3;
  t3 = necrosis_bootstrap_rite_3(UINT64_C(17), t2);
  l4 = t3;
  t4 = l4;
  t5 = l1;
  t6 = necrosis_rt_div_wrapping(t4, t5);
  t7 = necrosis_rt_rem(t6, UINT64_C(2));
  t8 = t7 == UINT64_C(0);
  if (t8) goto b1; else goto b2;
b1: ;
  t9 = l3;
  t10 = l4;
  t11 = l1;
  t12 = t10 + t11;
  necrosis_bootstrap_rite_20(UINT64_C(17), t9, t12);
  t13 = l2;
  t14 = *t13;
  t15 = l0;
  t16 = t15 * UINT64_C(2);
  t17 = l1;
  t18 = t16 + t17;
  t19 = t18 - UINT64_C(1);
  necrosis_bootstrap_rite_20(UINT64_C(2), t14, t19);
  t20 = l2;
  t21 = *t20;
  t22 = t21 + UINT64_C(1);
  t23 = l2;
  *t23 = t22;
  goto b3;
b2: ;
  goto b3;
b3: ;
  return;
}
static void necrosis_bootstrap_rite_69(void) {
  uint64_t l0;
  uint64_t l1;
  uint64_t l2;
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t l6;
  uint64_t l7;
  uint64_t l8;
  uint64_t l9;
  uint64_t l10;
  uint64_t l11;
  uint64_t l12;
  uint64_t l13;
  uint64_t l14;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t t24;
  uint64_t t25;
  uint64_t t26;
  uint64_t t27;
  uint64_t t28;
  uint64_t t29;
  uint64_t t30;
  uint64_t t31;
  uint64_t t32;
  uint64_t t33;
  uint64_t t34;
  uint64_t * t35;
  uint64_t t36;
  uint64_t t37;
  uint64_t t38;
  uint64_t t39;
  uint64_t t40;
  uint64_t t41;
  uint64_t t42;
  uint64_t t43;
  uint64_t t44;
  uint64_t t45;
  uint64_t t46;
  uint64_t t47;
  uint64_t t48;
  uint64_t t49;
  uint64_t t50;
  uint64_t t51;
  uint64_t t52;
  uint64_t t53;
  uint64_t t54;
  uint64_t t55;
  uint64_t t56;
  uint64_t t57;
  uint64_t t58;
  uint64_t t59;
  uint64_t * t60;
  uint64_t t61;
  uint64_t t62;
  uint64_t t63;
  uint64_t t64;
  uint64_t t65;
  uint64_t t66;
  uint64_t t67;
  uint64_t t68;
  uint64_t t69;
  uint64_t t70;
  uint64_t t71;
  uint64_t t72;
  uint64_t t73;
  uint64_t t74;
  uint64_t t75;
  uint64_t t76;
  uint64_t t77;
  uint64_t t78;
  void * t79;
  void * t80;
  uint64_t t81;
  void * t82;
  void * t83;
  void * t84;
  uint64_t t85;
  uint64_t t86;
  t0 = necrosis_bootstrap_rite_2(UINT64_C(16));
  l0 = t0;
  t1 = l0;
  t2 = t1 == UINT64_C(0);
  if (t2) goto b1; else goto b2;
b1: ;
  return;
b2: ;
  t3 = necrosis_bootstrap_rite_2(UINT64_C(13));
  l1 = t3;
  t4 = l1;
  l2 = UINT64_C(0);
  goto b3;
b3: ;
  t5 = l2;
  t6 = necrosis_bootstrap_signed_value(t5) < necrosis_bootstrap_signed_value(t4);
  if (t6) goto b4; else goto b5;
b4: ;
  necrosis_bootstrap_rite_21(UINT64_C(17), UINT64_C(0));
  t7 = UINT64_C(0) - UINT64_C(1);
  necrosis_bootstrap_rite_21(UINT64_C(17), t7);
  t8 = l2;
  t9 = t8 + UINT64_C(1);
  l2 = t9;
  goto b3;
b5: ;
  l3 = UINT64_C(0);
  t10 = l1;
  l4 = UINT64_C(1);
  goto b6;
b6: ;
  t11 = l4;
  t12 = necrosis_bootstrap_signed_value(t11) < necrosis_bootstrap_signed_value(t10);
  if (t12) goto b7; else goto b8;
b7: ;
  t13 = l4;
  t14 = necrosis_bootstrap_rite_3(UINT64_C(13), t13);
  l5 = t14;
  goto b9;
b8: ;
  goto b18;
b9: ;
  t15 = l5;
  t16 = necrosis_bootstrap_signed_value(t15) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t16) goto b10; else goto b11;
b10: ;
  t17 = l5;
  t18 = necrosis_bootstrap_rite_3(UINT64_C(14), t17);
  l6 = t18;
  t19 = l6;
  t20 = necrosis_bootstrap_signed_value(t19) > necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t20) goto b12; else goto b13;
b11: ;
  t39 = l4;
  t40 = t39 + UINT64_C(1);
  l4 = t40;
  goto b6;
b12: ;
  t21 = necrosis_bootstrap_rite_2(UINT64_C(18));
  l7 = t21;
  t22 = l4;
  necrosis_bootstrap_rite_21(UINT64_C(18), t22);
  t23 = l6;
  t24 = t23 * UINT64_C(2);
  t25 = t24 + UINT64_C(1);
  t26 = necrosis_bootstrap_rite_3(UINT64_C(17), t25);
  necrosis_bootstrap_rite_21(UINT64_C(18), t26);
  t27 = l6;
  t28 = t27 * UINT64_C(2);
  t29 = t28 + UINT64_C(1);
  t30 = l7;
  necrosis_bootstrap_rite_20(UINT64_C(17), t29, t30);
  goto b17;
b13: ;
  l8 = UINT64_C(2);
  t31 = l6;
  t32 = t31 == UINT64_C(18446744069414584319);
  if (t32) goto b14; else goto b15;
b14: ;
  l8 = UINT64_C(1);
  goto b16;
b15: ;
  goto b16;
b16: ;
  t33 = l4;
  t34 = l8;
  t35 = &l3;
  necrosis_bootstrap_rite_68(t33, t34, t35);
  goto b17;
b17: ;
  t36 = l5;
  t37 = t36 + UINT64_C(1);
  t38 = necrosis_bootstrap_rite_3(UINT64_C(14), t37);
  l5 = t38;
  goto b9;
b18: ;
  t41 = l3;
  t42 = necrosis_bootstrap_signed_value(t41) > necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t42) goto b19; else goto b20;
b19: ;
  t43 = l3;
  t44 = t43 - UINT64_C(1);
  l3 = t44;
  t45 = l3;
  t46 = necrosis_bootstrap_rite_3(UINT64_C(2), t45);
  l9 = t46;
  t47 = l9;
  t48 = necrosis_rt_rem(t47, UINT64_C(2));
  t49 = t48 + UINT64_C(1);
  l10 = t49;
  t50 = l9;
  t51 = necrosis_rt_div_wrapping(t50, UINT64_C(2));
  t52 = t51 * UINT64_C(2);
  t53 = t52 + UINT64_C(1);
  t54 = necrosis_bootstrap_rite_3(UINT64_C(17), t53);
  l11 = t54;
  goto b21;
b20: ;
  t64 = l0;
  t65 = necrosis_rt_div_wrapping(t64, UINT64_C(2));
  l12 = UINT64_C(0);
  goto b24;
b21: ;
  t55 = l11;
  t56 = necrosis_bootstrap_signed_value(t55) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t56) goto b22; else goto b23;
b22: ;
  t57 = l11;
  t58 = necrosis_bootstrap_rite_3(UINT64_C(18), t57);
  t59 = l10;
  t60 = &l3;
  necrosis_bootstrap_rite_68(t58, t59, t60);
  t61 = l11;
  t62 = t61 + UINT64_C(1);
  t63 = necrosis_bootstrap_rite_3(UINT64_C(18), t62);
  l11 = t63;
  goto b21;
b23: ;
  goto b18;
b24: ;
  t66 = l12;
  t67 = necrosis_bootstrap_signed_value(t66) < necrosis_bootstrap_signed_value(t65);
  if (t67) goto b25; else goto b26;
b25: ;
  t68 = l12;
  t69 = t68 * UINT64_C(2);
  t70 = necrosis_bootstrap_rite_3(UINT64_C(16), t69);
  l13 = t70;
  t71 = l13;
  t72 = t71 * UINT64_C(2);
  t73 = necrosis_bootstrap_rite_3(UINT64_C(17), t72);
  t74 = t73 != UINT64_C(1);
  if (t74) goto b27; else goto b28;
b26: ;
  return;
b27: ;
  t75 = l12;
  t76 = t75 * UINT64_C(2);
  t77 = t76 + UINT64_C(1);
  t78 = necrosis_bootstrap_rite_3(UINT64_C(16), t77);
  l14 = t78;
  t79 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t80 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t79, (uintptr_t)t80);
  t81 = l14;
  t82 = necrosis_bootstrap_hold(necrosis_rt_display_int(t81));
  necrosis_rt_vec_push_bits(t79, (uintptr_t)t82);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[76]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 75,
      "\072\040\163\164\141\143\153\040\162\145\146\145\162\145\156\143\145\163\040\143\141\156\040\157\156\154\171\040\151\156\151\164"
      "\151\141\154\151\172\145\040\141\040\162\145\143\157\162\144\040\143\162\145\141\164\145\144\040\151\156\040\164\150\145\040\143"
      "\165\162\162\145\156\164\040\162\151\164\145"};
    t83 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t79, (uintptr_t)t83);
  t84 = necrosis_bootstrap_hold(necrosis_rt_format_join(t79));
  necrosis_rt_release(t79);
  necrosis_rt_panic(t84);
b28: ;
  t85 = l12;
  t86 = t85 + UINT64_C(1);
  l12 = t86;
  goto b24;
}
static void necrosis_bootstrap_rite_78(uint64_t l0, uint64_t l1, uint64_t l2, uint64_t l3, uint64_t l4) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  t0 = l1;
  t1 = t0 + UINT64_C(1);
  necrosis_bootstrap_rite_51(t1);
  t2 = l0;
  t3 = t2 + UINT64_C(1);
  necrosis_bootstrap_rite_21(UINT64_C(19), t3);
  t4 = l1;
  t5 = t4 + UINT64_C(1);
  necrosis_bootstrap_rite_21(UINT64_C(19), t5);
  t6 = l2;
  necrosis_bootstrap_rite_21(UINT64_C(19), t6);
  t7 = l3;
  necrosis_bootstrap_rite_21(UINT64_C(19), t7);
  t8 = necrosis_bootstrap_rite_24();
  necrosis_bootstrap_rite_21(UINT64_C(19), t8);
  t9 = l4;
  necrosis_bootstrap_rite_21(UINT64_C(19), t9);
  return;
}
static void necrosis_bootstrap_rite_79(uint64_t l0, uint64_t l1, uint64_t l2, uint64_t l3, uint64_t l4) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  t0 = l0;
  necrosis_bootstrap_rite_51(t0);
  t1 = l0;
  necrosis_bootstrap_rite_21(UINT64_C(20), t1);
  t2 = l1;
  necrosis_bootstrap_rite_21(UINT64_C(20), t2);
  t3 = l2;
  necrosis_bootstrap_rite_21(UINT64_C(20), t3);
  t4 = l3;
  necrosis_bootstrap_rite_21(UINT64_C(20), t4);
  t5 = necrosis_bootstrap_rite_24();
  necrosis_bootstrap_rite_21(UINT64_C(20), t5);
  t6 = l4;
  necrosis_bootstrap_rite_21(UINT64_C(20), t6);
  return;
}
static void necrosis_bootstrap_rite_80(uint64_t l0, uint64_t l1, uint64_t l2, uint64_t l3, uint64_t l4) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  t0 = l1;
  t1 = t0 + UINT64_C(1);
  necrosis_bootstrap_rite_51(t1);
  t2 = l0;
  t3 = t2 + UINT64_C(1);
  t4 = l1;
  t5 = t4 + UINT64_C(1);
  t6 = l2;
  t7 = l3;
  t8 = l4;
  necrosis_bootstrap_rite_79(t3, t5, t6, t7, t8);
  return;
}
static void necrosis_bootstrap_rite_81(uint64_t l0, uint64_t l1, uint64_t l2, uint64_t l3, uint64_t l4) {
  uint64_t l5;
  uint64_t l6;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t t24;
  t0 = l2;
  t1 = !t0;
  if (t1) goto b1; else goto b2;
b1: ;
  t2 = l3;
  t3 = !t2;
  l5 = t3;
  goto b3;
b2: ;
  l5 = 0;
  goto b3;
b3: ;
  t4 = l5;
  if (t4) goto b4; else goto b5;
b4: ;
  t5 = l0;
  t6 = l1;
  necrosis_bootstrap_rite_53(t5, t6);
  return;
b5: ;
  t7 = l0;
  t8 = t7 + UINT64_C(1);
  necrosis_bootstrap_rite_51(t8);
  t9 = l3;
  if (t9) goto b6; else goto b7;
b6: ;
  t10 = l0;
  t11 = t10 + UINT64_C(1);
  l6 = t11;
  t12 = l2;
  if (t12) goto b8; else goto b9;
b7: ;
  t19 = l1;
  t20 = t19 + UINT64_C(1);
  necrosis_bootstrap_rite_51(t20);
  t21 = l0;
  t22 = t21 + UINT64_C(1);
  necrosis_bootstrap_rite_21(UINT64_C(26), t22);
  t23 = l1;
  t24 = t23 + UINT64_C(1);
  necrosis_bootstrap_rite_21(UINT64_C(26), t24);
  goto b11;
b8: ;
  t13 = l6;
  t14 = UINT64_C(0) - t13;
  l6 = t14;
  goto b10;
b9: ;
  goto b10;
b10: ;
  t15 = l1;
  t16 = t15 + UINT64_C(1);
  t17 = l6;
  t18 = l4;
  necrosis_bootstrap_rite_79(t16, t17, UINT64_C(0), UINT64_C(1), t18);
  goto b11;
b11: ;
  return;
}
static uint64_t necrosis_bootstrap_rite_82(uint64_t l0) {
  uint64_t l1;
  uint64_t l2;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  goto b1;
b1: ;
  t0 = necrosis_bootstrap_rite_2(UINT64_C(25));
  t1 = l0;
  t2 = necrosis_bootstrap_signed_value(t0) <= necrosis_bootstrap_signed_value(t1);
  if (t2) goto b2; else goto b3;
b2: ;
  t3 = UINT64_C(0) - UINT64_C(1);
  necrosis_bootstrap_rite_21(UINT64_C(25), t3);
  goto b1;
b3: ;
  t4 = l0;
  t5 = necrosis_bootstrap_rite_3(UINT64_C(25), t4);
  l1 = t5;
  t6 = l1;
  t7 = necrosis_bootstrap_signed_value(t6) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t7) goto b4; else goto b5;
b4: ;
  t8 = l1;
  return t8;
b5: ;
  t9 = necrosis_bootstrap_rite_2(UINT64_C(13));
  l2 = t9;
  t10 = UINT64_C(0) - UINT64_C(1);
  necrosis_bootstrap_rite_21(UINT64_C(13), t10);
  t11 = l0;
  t12 = l2;
  necrosis_bootstrap_rite_20(UINT64_C(25), t11, t12);
  t13 = l2;
  return t13;
}
static void necrosis_bootstrap_rite_83(uint64_t l0, uint64_t l1, uint64_t * l2) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t * t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t * t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t * t12;
  t0 = l0;
  t1 = necrosis_bootstrap_rite_3(UINT64_C(21), t0);
  t2 = l1;
  t3 = t1 != t2;
  if (t3) goto b1; else goto b2;
b1: ;
  t4 = l0;
  t5 = l1;
  necrosis_bootstrap_rite_20(UINT64_C(21), t4, t5);
  t6 = l2;
  t7 = *t6;
  t8 = l0;
  necrosis_bootstrap_rite_20(UINT64_C(2), t7, t8);
  t9 = l2;
  t10 = *t9;
  t11 = t10 + UINT64_C(1);
  t12 = l2;
  *t12 = t11;
  goto b3;
b2: ;
  goto b3;
b3: ;
  return;
}
static void necrosis_bootstrap_rite_84(uint64_t l0, uint64_t l1) {
  uint64_t l2;
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t t24;
  uint64_t t25;
  uint64_t t26;
  uint64_t t27;
  uint64_t t28;
  uint64_t t29;
  uint64_t t30;
  l2 = UINT64_C(0);
  t0 = l0;
  l3 = t0;
  goto b1;
b1: ;
  t1 = l3;
  t2 = necrosis_bootstrap_signed_value(t1) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t2) goto b2; else goto b3;
b2: ;
  t3 = l3;
  t4 = t3 * UINT64_C(4);
  t5 = t4 + UINT64_C(1);
  t6 = necrosis_bootstrap_rite_3(UINT64_C(0), t5);
  l4 = t6;
  goto b4;
b3: ;
  return;
b4: ;
  t7 = l4;
  t8 = necrosis_bootstrap_signed_value(t7) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t8) goto b5; else goto b6;
b5: ;
  t9 = l4;
  t10 = necrosis_bootstrap_rite_3(UINT64_C(1), t9);
  l5 = t10;
  t11 = l5;
  t12 = necrosis_bootstrap_rite_3(UINT64_C(22), t11);
  t13 = l1;
  t14 = t12 != t13;
  if (t14) goto b7; else goto b8;
b6: ;
  t24 = UINT64_C(0) - UINT64_C(1);
  l3 = t24;
  t25 = l2;
  t26 = necrosis_bootstrap_signed_value(t25) > necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t26) goto b10; else goto b11;
b7: ;
  t15 = l5;
  t16 = l1;
  necrosis_bootstrap_rite_20(UINT64_C(22), t15, t16);
  t17 = l2;
  t18 = l5;
  necrosis_bootstrap_rite_20(UINT64_C(3), t17, t18);
  t19 = l2;
  t20 = t19 + UINT64_C(1);
  l2 = t20;
  goto b9;
b8: ;
  goto b9;
b9: ;
  t21 = l4;
  t22 = t21 + UINT64_C(3);
  t23 = necrosis_bootstrap_rite_3(UINT64_C(1), t22);
  l4 = t23;
  goto b4;
b10: ;
  t27 = l2;
  t28 = t27 - UINT64_C(1);
  l2 = t28;
  t29 = l2;
  t30 = necrosis_bootstrap_rite_3(UINT64_C(3), t29);
  l3 = t30;
  goto b12;
b11: ;
  goto b12;
b12: ;
  goto b1;
}
static void necrosis_bootstrap_rite_85(uint64_t l0, uint64_t l1, uint64_t * l2) {
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t l6;
  uint64_t l7;
  uint64_t l8;
  uint64_t l9;
  uint64_t l10;
  uint64_t l11;
  uint64_t l12;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t t24;
  uint64_t t25;
  uint64_t t26;
  uint64_t t27;
  uint64_t t28;
  uint64_t t29;
  uint64_t t30;
  uint64_t t31;
  uint64_t t32;
  uint64_t t33;
  uint64_t t34;
  uint64_t t35;
  uint64_t t36;
  uint64_t t37;
  uint64_t t38;
  uint64_t t39;
  uint64_t t40;
  uint64_t t41;
  uint64_t t42;
  uint64_t t43;
  uint64_t t44;
  uint64_t t45;
  uint64_t * t46;
  uint64_t t47;
  uint64_t t48;
  uint64_t t49;
  uint64_t t50;
  uint64_t t51;
  uint64_t * t52;
  uint64_t t53;
  uint64_t t54;
  uint64_t t55;
  uint64_t t56;
  uint64_t t57;
  uint64_t t58;
  uint64_t t59;
  uint64_t t60;
  uint64_t t61;
  uint64_t t62;
  uint64_t t63;
  uint64_t t64;
  uint64_t t65;
  t0 = l1;
  t1 = t0 + UINT64_C(4);
  t2 = necrosis_bootstrap_rite_3(UINT64_C(20), t1);
  l3 = t2;
  t3 = l1;
  t4 = t3 + UINT64_C(5);
  t5 = necrosis_bootstrap_rite_3(UINT64_C(20), t4);
  l4 = t5;
  t6 = l1;
  t7 = t6 + UINT64_C(1);
  t8 = necrosis_bootstrap_rite_3(UINT64_C(20), t7);
  l5 = t8;
  t9 = l0;
  t10 = necrosis_bootstrap_rite_3(UINT64_C(23), t9);
  l6 = t10;
  goto b1;
b1: ;
  t11 = l6;
  t12 = necrosis_bootstrap_signed_value(t11) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t12) goto b2; else goto b3;
b2: ;
  t13 = l6;
  t14 = necrosis_bootstrap_rite_3(UINT64_C(24), t13);
  l7 = t14;
  t15 = l1;
  t16 = t15 + UINT64_C(3);
  t17 = necrosis_bootstrap_rite_3(UINT64_C(20), t16);
  t18 = t17 != UINT64_C(0);
  if (t18) goto b5; else goto b4;
b3: ;
  return;
b4: ;
  t19 = l7;
  t20 = t19 + UINT64_C(3);
  t21 = necrosis_bootstrap_rite_3(UINT64_C(19), t20);
  t22 = t21 != UINT64_C(0);
  l8 = t22;
  goto b6;
b5: ;
  l8 = 1;
  goto b6;
b6: ;
  t23 = l8;
  if (t23) goto b8; else goto b7;
b7: ;
  t24 = l1;
  t25 = t24 + UINT64_C(2);
  t26 = necrosis_bootstrap_rite_3(UINT64_C(20), t25);
  t27 = l7;
  t28 = t27 + UINT64_C(2);
  t29 = necrosis_bootstrap_rite_3(UINT64_C(19), t28);
  t30 = t26 == t29;
  l9 = t30;
  goto b9;
b8: ;
  l9 = 1;
  goto b9;
b9: ;
  t31 = l9;
  if (t31) goto b10; else goto b11;
b10: ;
  t32 = l7;
  t33 = t32 + UINT64_C(4);
  t34 = necrosis_bootstrap_rite_3(UINT64_C(19), t33);
  l10 = t34;
  t35 = l10;
  t36 = l3;
  t37 = t35 == t36;
  if (t37) goto b12; else goto b13;
b11: ;
  goto b24;
b12: ;
  t38 = l7;
  t39 = t38 + UINT64_C(5);
  t40 = necrosis_bootstrap_rite_3(UINT64_C(19), t39);
  t41 = l4;
  t42 = necrosis_bootstrap_signed_value(t40) < necrosis_bootstrap_signed_value(t41);
  l11 = t42;
  goto b14;
b13: ;
  l11 = 0;
  goto b14;
b14: ;
  t43 = l11;
  l12 = t43;
  t44 = l12;
  t45 = !t44;
  if (t45) goto b15; else goto b16;
b15: ;
  t46 = l2;
  t47 = *t46;
  t48 = !t47;
  if (t48) goto b17; else goto b18;
b16: ;
  goto b20;
b17: ;
  t49 = l3;
  t50 = l1;
  t51 = t50 + UINT64_C(1);
  necrosis_bootstrap_rite_84(t49, t51);
  t52 = l2;
  *t52 = 1;
  goto b19;
b18: ;
  goto b19;
b19: ;
  t53 = l10;
  t54 = necrosis_bootstrap_rite_3(UINT64_C(22), t53);
  t55 = l1;
  t56 = t55 + UINT64_C(1);
  t57 = t54 == t56;
  l12 = t57;
  goto b20;
b20: ;
  t58 = l12;
  if (t58) goto b21; else goto b22;
b21: ;
  t59 = l5;
  t60 = l7;
  t61 = t60 + UINT64_C(1);
  t62 = necrosis_bootstrap_rite_3(UINT64_C(19), t61);
  necrosis_bootstrap_rite_50(t59, t62);
  goto b23;
b22: ;
  goto b23;
b23: ;
  goto b24;
b24: ;
  t63 = l6;
  t64 = t63 + UINT64_C(1);
  t65 = necrosis_bootstrap_rite_3(UINT64_C(24), t64);
  l6 = t65;
  goto b1;
}
static void necrosis_bootstrap_rite_86(uint64_t l0, uint64_t l1, uint64_t l2, uint64_t l3) {
  uint64_t l4;
  uint64_t l5;
  uint64_t l6;
  uint64_t l7;
  uint64_t l8;
  uint64_t l9;
  uint64_t l10;
  uint64_t l11;
  uint64_t l12;
  uint64_t t0;
  uint64_t t1;
  uint64_t * t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t * t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t t24;
  uint64_t t25;
  uint64_t t26;
  uint64_t t27;
  uint64_t t28;
  uint64_t t29;
  uint64_t t30;
  uint64_t * t31;
  uint64_t t32;
  uint64_t t33;
  uint64_t t34;
  uint64_t t35;
  uint64_t t36;
  uint64_t t37;
  uint64_t t38;
  uint64_t t39;
  uint64_t t40;
  uint64_t t41;
  uint64_t t42;
  uint64_t t43;
  uint64_t t44;
  uint64_t t45;
  uint64_t t46;
  uint64_t t47;
  uint64_t t48;
  uint64_t t49;
  uint64_t t50;
  uint64_t t51;
  uint64_t t52;
  uint64_t t53;
  uint64_t t54;
  uint64_t t55;
  uint64_t t56;
  uint64_t t57;
  uint64_t t58;
  uint64_t t59;
  l4 = UINT64_C(0);
  l5 = 0;
  t0 = l0;
  t1 = l2;
  t2 = &l4;
  necrosis_bootstrap_rite_83(t0, t1, t2);
  goto b1;
b1: ;
  t3 = l4;
  t4 = necrosis_bootstrap_signed_value(t3) > necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t4) goto b2; else goto b3;
b2: ;
  t5 = l4;
  t6 = t5 - UINT64_C(1);
  l4 = t6;
  t7 = l4;
  t8 = necrosis_bootstrap_rite_3(UINT64_C(2), t7);
  l6 = t8;
  t9 = l6;
  t10 = necrosis_bootstrap_rite_3(UINT64_C(13), t9);
  l7 = t10;
  goto b4;
b3: ;
  return;
b4: ;
  t11 = l7;
  t12 = necrosis_bootstrap_signed_value(t11) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t12) goto b5; else goto b6;
b5: ;
  t13 = l7;
  t14 = necrosis_bootstrap_rite_3(UINT64_C(14), t13);
  l8 = t14;
  t15 = l8;
  t16 = necrosis_bootstrap_signed_value(t15) > necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t16) goto b7; else goto b8;
b6: ;
  goto b1;
b7: ;
  t17 = l8;
  t18 = l2;
  t19 = &l4;
  necrosis_bootstrap_rite_83(t17, t18, t19);
  goto b9;
b8: ;
  goto b9;
b9: ;
  t20 = l8;
  t21 = t20 == UINT64_C(18446744069414584319);
  if (t21) goto b10; else goto b11;
b10: ;
  t22 = l3;
  if (t22) goto b12; else goto b13;
b11: ;
  t32 = l3;
  t33 = !t32;
  if (t33) goto b15; else goto b16;
b12: ;
  t23 = necrosis_bootstrap_rite_2(UINT64_C(24));
  l9 = t23;
  t24 = l1;
  necrosis_bootstrap_rite_21(UINT64_C(24), t24);
  t25 = l6;
  t26 = necrosis_bootstrap_rite_3(UINT64_C(23), t25);
  necrosis_bootstrap_rite_21(UINT64_C(24), t26);
  t27 = l6;
  t28 = l9;
  necrosis_bootstrap_rite_20(UINT64_C(23), t27, t28);
  goto b14;
b13: ;
  t29 = l6;
  t30 = l1;
  t31 = &l5;
  necrosis_bootstrap_rite_85(t29, t30, t31);
  goto b14;
b14: ;
  goto b33;
b15: ;
  t34 = l8;
  t35 = t34 == UINT64_C(18446744069414584318);
  l10 = t35;
  goto b17;
b16: ;
  l10 = 0;
  goto b17;
b17: ;
  t36 = l10;
  if (t36) goto b18; else goto b19;
b18: ;
  t37 = l6;
  t38 = necrosis_bootstrap_rite_2(UINT64_C(25));
  t39 = necrosis_bootstrap_signed_value(t37) < necrosis_bootstrap_signed_value(t38);
  if (t39) goto b20; else goto b21;
b19: ;
  t48 = l3;
  t49 = !t48;
  if (t49) goto b26; else goto b27;
b20: ;
  t40 = l6;
  t41 = necrosis_bootstrap_rite_3(UINT64_C(25), t40);
  l11 = t41;
  t42 = l11;
  t43 = necrosis_bootstrap_signed_value(t42) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t43) goto b22; else goto b23;
b21: ;
  goto b25;
b22: ;
  t44 = l1;
  t45 = t44 + UINT64_C(1);
  t46 = necrosis_bootstrap_rite_3(UINT64_C(20), t45);
  t47 = l11;
  necrosis_bootstrap_rite_50(t46, t47);
  goto b24;
b23: ;
  goto b24;
b24: ;
  goto b25;
b25: ;
  goto b32;
b26: ;
  t50 = l8;
  t51 = necrosis_bootstrap_signed_value(t50) < necrosis_bootstrap_signed_value(UINT64_C(0));
  l12 = t51;
  goto b28;
b27: ;
  l12 = 0;
  goto b28;
b28: ;
  t52 = l12;
  if (t52) goto b29; else goto b30;
b29: ;
  t53 = l1;
  t54 = t53 + UINT64_C(1);
  t55 = necrosis_bootstrap_rite_3(UINT64_C(20), t54);
  t56 = l8;
  necrosis_bootstrap_rite_50(t55, t56);
  goto b31;
b30: ;
  goto b31;
b31: ;
  goto b32;
b32: ;
  goto b33;
b33: ;
  t57 = l7;
  t58 = t57 + UINT64_C(1);
  t59 = necrosis_bootstrap_rite_3(UINT64_C(14), t58);
  l7 = t59;
  goto b4;
}
static void necrosis_bootstrap_rite_87(void) {
  uint64_t l0;
  uint64_t l1;
  uint64_t l2;
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t l6;
  uint64_t l7;
  uint64_t l8;
  uint64_t l9;
  uint64_t l10;
  uint64_t l11;
  uint64_t l12;
  uint64_t l13;
  uint64_t l14;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t t24;
  uint64_t t25;
  uint64_t t26;
  uint64_t t27;
  uint64_t t28;
  uint64_t t29;
  uint64_t t30;
  uint64_t t31;
  uint64_t t32;
  uint64_t t33;
  uint64_t t34;
  uint64_t t35;
  uint64_t t36;
  uint64_t t37;
  uint64_t t38;
  uint64_t t39;
  uint64_t t40;
  uint64_t t41;
  uint64_t t42;
  uint64_t t43;
  uint64_t t44;
  uint64_t t45;
  uint64_t t46;
  uint64_t t47;
  uint64_t t48;
  uint64_t t49;
  uint64_t t50;
  uint64_t t51;
  uint64_t t52;
  uint64_t t53;
  uint64_t t54;
  uint64_t t55;
  uint64_t t56;
  uint64_t t57;
  uint64_t t58;
  uint64_t t59;
  uint64_t t60;
  uint64_t t61;
  uint64_t t62;
  uint64_t t63;
  uint64_t t64;
  uint64_t t65;
  uint64_t t66;
  uint64_t t67;
  uint64_t t68;
  uint64_t t69;
  uint64_t t70;
  uint64_t t71;
  uint64_t t72;
  uint64_t t73;
  uint64_t t74;
  uint64_t t75;
  uint64_t t76;
  uint64_t t77;
  uint64_t t78;
  uint64_t t79;
  uint64_t t80;
  uint64_t t81;
  uint64_t t82;
  uint64_t t83;
  uint64_t t84;
  uint64_t t85;
  uint64_t t86;
  uint64_t t87;
  uint64_t t88;
  t0 = necrosis_bootstrap_rite_2(UINT64_C(19));
  l0 = t0;
  t1 = necrosis_bootstrap_rite_2(UINT64_C(20));
  l1 = t1;
  t2 = l1;
  t3 = t2 == UINT64_C(0);
  if (t3) goto b1; else goto b2;
b1: ;
  return;
b2: ;
  t4 = necrosis_bootstrap_rite_2(UINT64_C(26));
  t5 = necrosis_rt_div_wrapping(t4, UINT64_C(2));
  l2 = UINT64_C(0);
  goto b3;
b3: ;
  t6 = l2;
  t7 = necrosis_bootstrap_signed_value(t6) < necrosis_bootstrap_signed_value(t5);
  if (t7) goto b4; else goto b5;
b4: ;
  t8 = l2;
  t9 = t8 * UINT64_C(2);
  t10 = necrosis_bootstrap_rite_3(UINT64_C(26), t9);
  l3 = t10;
  t11 = l2;
  t12 = t11 * UINT64_C(2);
  t13 = t12 + UINT64_C(1);
  t14 = necrosis_bootstrap_rite_3(UINT64_C(26), t13);
  l4 = t14;
  t15 = l3;
  t16 = necrosis_bootstrap_rite_82(t15);
  t17 = l4;
  necrosis_bootstrap_rite_50(t16, t17);
  t18 = l2;
  t19 = t18 + UINT64_C(1);
  l2 = t19;
  goto b3;
b5: ;
  t20 = l1;
  t21 = necrosis_rt_div_wrapping(t20, UINT64_C(6));
  l5 = UINT64_C(0);
  goto b6;
b6: ;
  t22 = l5;
  t23 = necrosis_bootstrap_signed_value(t22) < necrosis_bootstrap_signed_value(t21);
  if (t23) goto b7; else goto b8;
b7: ;
  t24 = l5;
  t25 = t24 * UINT64_C(6);
  l6 = t25;
  t26 = l6;
  t27 = t26 + UINT64_C(1);
  t28 = necrosis_bootstrap_rite_3(UINT64_C(20), t27);
  l7 = t28;
  t29 = l7;
  t30 = necrosis_bootstrap_signed_value(t29) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t30) goto b9; else goto b10;
b8: ;
  t49 = necrosis_bootstrap_rite_2(UINT64_C(13));
  l9 = UINT64_C(0);
  goto b15;
b9: ;
  t31 = l6;
  t32 = t31 + UINT64_C(1);
  t33 = l7;
  t34 = UINT64_C(0) - t33;
  t35 = necrosis_bootstrap_rite_82(t34);
  necrosis_bootstrap_rite_20(UINT64_C(20), t32, t35);
  goto b14;
b10: ;
  t36 = l7;
  t37 = t36 == UINT64_C(0);
  if (t37) goto b11; else goto b12;
b11: ;
  t38 = necrosis_bootstrap_rite_2(UINT64_C(13));
  l8 = t38;
  t39 = UINT64_C(0) - UINT64_C(1);
  necrosis_bootstrap_rite_21(UINT64_C(13), t39);
  t40 = l6;
  t41 = t40 + UINT64_C(1);
  t42 = l8;
  necrosis_bootstrap_rite_20(UINT64_C(20), t41, t42);
  t43 = l8;
  necrosis_bootstrap_rite_21(UINT64_C(15), t43);
  t44 = l6;
  t45 = t44 + UINT64_C(5);
  t46 = necrosis_bootstrap_rite_3(UINT64_C(20), t45);
  necrosis_bootstrap_rite_21(UINT64_C(15), t46);
  goto b13;
b12: ;
  goto b13;
b13: ;
  goto b14;
b14: ;
  t47 = l5;
  t48 = t47 + UINT64_C(1);
  l5 = t48;
  goto b6;
b15: ;
  t50 = l9;
  t51 = necrosis_bootstrap_signed_value(t50) < necrosis_bootstrap_signed_value(t49);
  if (t51) goto b16; else goto b17;
b16: ;
  necrosis_bootstrap_rite_21(UINT64_C(21), UINT64_C(0));
  t52 = UINT64_C(0) - UINT64_C(1);
  necrosis_bootstrap_rite_21(UINT64_C(23), t52);
  t53 = l9;
  t54 = t53 + UINT64_C(1);
  l9 = t54;
  goto b15;
b17: ;
  t55 = necrosis_bootstrap_rite_2(UINT64_C(0));
  t56 = necrosis_rt_div_wrapping(t55, UINT64_C(4));
  l10 = UINT64_C(0);
  goto b18;
b18: ;
  t57 = l10;
  t58 = necrosis_bootstrap_signed_value(t57) < necrosis_bootstrap_signed_value(t56);
  if (t58) goto b19; else goto b20;
b19: ;
  necrosis_bootstrap_rite_21(UINT64_C(22), UINT64_C(0));
  t59 = l10;
  t60 = t59 + UINT64_C(1);
  l10 = t60;
  goto b18;
b20: ;
  t61 = l0;
  t62 = necrosis_rt_div_wrapping(t61, UINT64_C(6));
  l11 = UINT64_C(0);
  goto b21;
b21: ;
  t63 = l11;
  t64 = necrosis_bootstrap_signed_value(t63) < necrosis_bootstrap_signed_value(t62);
  if (t64) goto b22; else goto b23;
b22: ;
  t65 = l11;
  t66 = t65 * UINT64_C(6);
  l12 = t66;
  t67 = l12;
  t68 = necrosis_bootstrap_rite_3(UINT64_C(19), t67);
  t69 = l12;
  t70 = l12;
  t71 = t70 + UINT64_C(1);
  necrosis_bootstrap_rite_86(t68, t69, t71, 1);
  t72 = l11;
  t73 = t72 + UINT64_C(1);
  l11 = t73;
  goto b21;
b23: ;
  t74 = l1;
  t75 = necrosis_rt_div_wrapping(t74, UINT64_C(6));
  l13 = UINT64_C(0);
  goto b24;
b24: ;
  t76 = l13;
  t77 = necrosis_bootstrap_signed_value(t76) < necrosis_bootstrap_signed_value(t75);
  if (t77) goto b25; else goto b26;
b25: ;
  t78 = l13;
  t79 = t78 * UINT64_C(6);
  l14 = t79;
  t80 = l14;
  t81 = necrosis_bootstrap_rite_3(UINT64_C(20), t80);
  t82 = l14;
  t83 = l0;
  t84 = l14;
  t85 = t83 + t84;
  t86 = t85 + UINT64_C(1);
  necrosis_bootstrap_rite_86(t81, t82, t86, 0);
  t87 = l13;
  t88 = t87 + UINT64_C(1);
  l13 = t88;
  goto b24;
b26: ;
  return;
}
static void necrosis_bootstrap_rite_88(uint64_t l0, uint64_t l1, uint64_t * l2) {
  uint64_t l3;
  uint64_t t0;
  uint64_t t1;
  void * t2;
  void * t3;
  uint64_t t4;
  void * t5;
  void * t6;
  void * t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t * t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t * t22;
  uint64_t t23;
  uint64_t t24;
  uint64_t * t25;
  t0 = l0;
  t1 = t0 == UINT64_C(0);
  if (t1) goto b1; else goto b2;
b1: ;
  t2 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t3 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t2, (uintptr_t)t3);
  t4 = l1;
  t5 = necrosis_bootstrap_hold(necrosis_rt_display_int(t4));
  necrosis_rt_vec_push_bits(t2, (uintptr_t)t5);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[52]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 51,
      "\072\040\162\145\164\165\162\156\040\166\141\154\165\145\040\142\157\162\162\157\167\163\040\141\040\154\157\143\141\154\040\151"
      "\156\040\164\150\145\040\143\165\162\162\145\156\164\040\146\162\141\155\145"};
    t6 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t2, (uintptr_t)t6);
  t7 = necrosis_bootstrap_hold(necrosis_rt_format_join(t2));
  necrosis_rt_release(t2);
  necrosis_rt_panic(t7);
b2: ;
  t8 = l0;
  t9 = necrosis_bootstrap_signed_value(t8) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t9) goto b3; else goto b4;
b3: ;
  t10 = UINT64_C(0) - UINT64_C(1);
  t11 = l0;
  t12 = t10 - t11;
  necrosis_bootstrap_rite_1(t12);
  return;
b4: ;
  t13 = l0;
  t14 = necrosis_bootstrap_rite_3(UINT64_C(13), t13);
  l3 = t14;
  t15 = l3;
  t16 = necrosis_bootstrap_signed_value(t15) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t16) goto b5; else goto b6;
b5: ;
  t17 = l0;
  t18 = UINT64_C(0) - UINT64_C(2);
  necrosis_bootstrap_rite_20(UINT64_C(13), t17, t18);
  t19 = l2;
  t20 = *t19;
  t21 = l3;
  necrosis_bootstrap_rite_20(UINT64_C(2), t20, t21);
  t22 = l2;
  t23 = *t22;
  t24 = t23 + UINT64_C(1);
  t25 = l2;
  *t25 = t24;
  goto b7;
b6: ;
  goto b7;
b7: ;
  return;
}
static void necrosis_bootstrap_rite_89(uint64_t l0) {
  uint64_t l1;
  uint64_t l2;
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t l6;
  uint64_t l7;
  uint64_t l8;
  uint64_t l9;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t t24;
  uint64_t t25;
  uint64_t t26;
  uint64_t t27;
  uint64_t t28;
  uint64_t t29;
  uint64_t t30;
  uint64_t t31;
  uint64_t t32;
  uint64_t t33;
  uint64_t t34;
  uint64_t t35;
  uint64_t t36;
  uint64_t t37;
  uint64_t t38;
  uint64_t t39;
  uint64_t t40;
  uint64_t * t41;
  uint64_t t42;
  uint64_t t43;
  uint64_t t44;
  uint64_t t45;
  uint64_t t46;
  uint64_t t47;
  uint64_t t48;
  uint64_t t49;
  uint64_t t50;
  uint64_t t51;
  uint64_t t52;
  uint64_t t53;
  uint64_t t54;
  uint64_t t55;
  uint64_t t56;
  uint64_t t57;
  uint64_t t58;
  uint64_t * t59;
  uint64_t t60;
  uint64_t t61;
  t0 = necrosis_bootstrap_rite_2(UINT64_C(15));
  t1 = t0 == UINT64_C(0);
  if (t1) goto b1; else goto b2;
b1: ;
  t2 = necrosis_bootstrap_rite_2(UINT64_C(16));
  t3 = t2 == UINT64_C(0);
  l1 = t3;
  goto b3;
b2: ;
  l1 = 0;
  goto b3;
b3: ;
  t4 = l1;
  if (t4) goto b4; else goto b5;
b4: ;
  t5 = necrosis_bootstrap_rite_2(UINT64_C(20));
  t6 = t5 == UINT64_C(0);
  l2 = t6;
  goto b6;
b5: ;
  l2 = 0;
  goto b6;
b6: ;
  t7 = l2;
  if (t7) goto b7; else goto b8;
b7: ;
  return;
b8: ;
  t8 = necrosis_bootstrap_rite_2(UINT64_C(10));
  t9 = t8 != UINT64_C(0);
  if (t9) goto b9; else goto b10;
b9: ;
  t10 = necrosis_bootstrap_rite_2(UINT64_C(0));
  t11 = necrosis_rt_div_wrapping(t10, UINT64_C(4));
  t12 = t11 * UINT64_C(3);
  l3 = UINT64_C(0);
  goto b11;
b10: ;
  goto b20;
b11: ;
  t13 = l3;
  t14 = necrosis_bootstrap_signed_value(t13) < necrosis_bootstrap_signed_value(t12);
  if (t14) goto b12; else goto b13;
b12: ;
  necrosis_bootstrap_rite_21(UINT64_C(12), UINT64_C(0));
  t15 = l3;
  t16 = t15 + UINT64_C(1);
  l3 = t16;
  goto b11;
b13: ;
  t17 = necrosis_bootstrap_rite_2(UINT64_C(10));
  l4 = UINT64_C(0);
  goto b14;
b14: ;
  t18 = l4;
  t19 = necrosis_bootstrap_signed_value(t18) < necrosis_bootstrap_signed_value(t17);
  if (t19) goto b15; else goto b16;
b15: ;
  t20 = l4;
  t21 = necrosis_bootstrap_rite_3(UINT64_C(10), t20);
  l5 = t21;
  t22 = l5;
  t23 = necrosis_bootstrap_signed_value(t22) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t23) goto b17; else goto b18;
b16: ;
  goto b20;
b17: ;
  t24 = l5;
  t25 = l4;
  t26 = l0;
  necrosis_bootstrap_rite_58(t24, t25, t26);
  goto b19;
b18: ;
  goto b19;
b19: ;
  t27 = l4;
  t28 = t27 + UINT64_C(1);
  l4 = t28;
  goto b14;
b20: ;
  necrosis_bootstrap_rite_69();
  necrosis_bootstrap_rite_87();
  t29 = necrosis_bootstrap_rite_2(UINT64_C(15));
  t30 = necrosis_rt_div_wrapping(t29, UINT64_C(2));
  l6 = UINT64_C(0);
  goto b21;
b21: ;
  t31 = l6;
  t32 = necrosis_bootstrap_signed_value(t31) < necrosis_bootstrap_signed_value(t30);
  if (t32) goto b22; else goto b23;
b22: ;
  l7 = UINT64_C(0);
  t33 = l6;
  t34 = t33 * UINT64_C(2);
  t35 = t34 + UINT64_C(1);
  t36 = necrosis_bootstrap_rite_3(UINT64_C(15), t35);
  l8 = t36;
  t37 = l6;
  t38 = t37 * UINT64_C(2);
  t39 = necrosis_bootstrap_rite_3(UINT64_C(15), t38);
  t40 = l8;
  t41 = &l7;
  necrosis_bootstrap_rite_88(t39, t40, t41);
  goto b24;
b23: ;
  return;
b24: ;
  t42 = l7;
  t43 = necrosis_bootstrap_signed_value(t42) > necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t43) goto b25; else goto b26;
b25: ;
  t44 = l7;
  t45 = t44 - UINT64_C(1);
  t46 = necrosis_bootstrap_rite_3(UINT64_C(2), t45);
  l9 = t46;
  t47 = l9;
  t48 = necrosis_bootstrap_signed_value(t47) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t48) goto b27; else goto b28;
b26: ;
  t60 = l6;
  t61 = t60 + UINT64_C(1);
  l6 = t61;
  goto b21;
b27: ;
  t49 = l7;
  t50 = t49 - UINT64_C(1);
  l7 = t50;
  goto b29;
b28: ;
  t51 = l7;
  t52 = t51 - UINT64_C(1);
  t53 = l9;
  t54 = t53 + UINT64_C(1);
  t55 = necrosis_bootstrap_rite_3(UINT64_C(14), t54);
  necrosis_bootstrap_rite_20(UINT64_C(2), t52, t55);
  t56 = l9;
  t57 = necrosis_bootstrap_rite_3(UINT64_C(14), t56);
  t58 = l8;
  t59 = &l7;
  necrosis_bootstrap_rite_88(t57, t58, t59);
  goto b29;
b29: ;
  goto b24;
}
static void necrosis_bootstrap_rite_90(uint64_t l0, uint64_t l1) {
  uint64_t l2;
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t l6;
  uint64_t l7;
  uint64_t l8;
  uint64_t l9;
  uint64_t l10;
  uint64_t l11;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t t24;
  uint64_t t25;
  uint64_t t26;
  uint64_t t27;
  uint64_t t28;
  uint64_t t29;
  uint64_t t30;
  uint64_t t31;
  uint64_t t32;
  uint64_t t33;
  uint64_t t34;
  uint64_t t35;
  uint64_t t36;
  uint64_t t37;
  uint64_t t38;
  uint64_t t39;
  uint64_t t40;
  uint64_t t41;
  uint64_t t42;
  uint64_t t43;
  uint64_t t44;
  void * t45;
  void * t46;
  uint64_t t47;
  void * t48;
  void * t49;
  uint64_t t50;
  void * t51;
  void * t52;
  void * t53;
  uint64_t t54;
  uint64_t t55;
  uint64_t t56;
  necrosis_bootstrap_rite_39();
  t0 = l0;
  necrosis_bootstrap_rite_40(t0);
  necrosis_bootstrap_rite_42();
  necrosis_bootstrap_rite_43();
  t1 = l1;
  necrosis_bootstrap_rite_38(t1);
  l2 = UINT64_C(0);
  goto b1;
b1: ;
  t2 = l2;
  t3 = necrosis_bootstrap_rite_2(UINT64_C(4));
  t4 = necrosis_bootstrap_signed_value(t2) < necrosis_bootstrap_signed_value(t3);
  if (t4) goto b2; else goto b3;
b2: ;
  t5 = l2;
  t6 = necrosis_bootstrap_rite_3(UINT64_C(4), t5);
  l3 = t6;
  t7 = l2;
  t8 = t7 + UINT64_C(1);
  t9 = necrosis_bootstrap_rite_3(UINT64_C(4), t8);
  l4 = t9;
  t10 = l2;
  t11 = t10 + UINT64_C(2);
  t12 = necrosis_bootstrap_rite_3(UINT64_C(4), t11);
  l5 = t12;
  t13 = l3;
  t14 = t13 * UINT64_C(2);
  t15 = necrosis_bootstrap_rite_3(UINT64_C(5), t14);
  l6 = t15;
  t16 = l3;
  t17 = t16 * UINT64_C(2);
  t18 = t17 + UINT64_C(1);
  t19 = necrosis_bootstrap_rite_3(UINT64_C(5), t18);
  l7 = t19;
  t20 = l4;
  t21 = t20 * UINT64_C(4);
  t22 = t21 + UINT64_C(2);
  t23 = necrosis_bootstrap_rite_3(UINT64_C(0), t22);
  l8 = t23;
  t24 = l6;
  t25 = l4;
  t26 = t24 == t25;
  if (t26) goto b4; else goto b5;
b3: ;
  t56 = l1;
  necrosis_bootstrap_rite_89(t56);
  return;
b4: ;
  t27 = l7;
  t28 = l5;
  t29 = necrosis_bootstrap_signed_value(t27) >= necrosis_bootstrap_signed_value(t28);
  l9 = t29;
  goto b6;
b5: ;
  l9 = 0;
  goto b6;
b6: ;
  t30 = l9;
  if (t30) goto b8; else goto b7;
b7: ;
  t31 = l8;
  t32 = l6;
  t33 = t32 * UINT64_C(4);
  t34 = t33 + UINT64_C(2);
  t35 = necrosis_bootstrap_rite_3(UINT64_C(0), t34);
  t36 = necrosis_bootstrap_signed_value(t31) < necrosis_bootstrap_signed_value(t35);
  l10 = t36;
  goto b9;
b8: ;
  l10 = 1;
  goto b9;
b9: ;
  t37 = l10;
  if (t37) goto b11; else goto b10;
b10: ;
  t38 = l8;
  t39 = l6;
  t40 = t39 * UINT64_C(4);
  t41 = t40 + UINT64_C(3);
  t42 = necrosis_bootstrap_rite_3(UINT64_C(0), t41);
  t43 = necrosis_bootstrap_signed_value(t38) >= necrosis_bootstrap_signed_value(t42);
  l11 = t43;
  goto b12;
b11: ;
  l11 = 1;
  goto b12;
b12: ;
  t44 = l11;
  if (t44) goto b13; else goto b14;
b13: ;
  t45 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t46 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t45, (uintptr_t)t46);
  t47 = l5;
  t48 = necrosis_bootstrap_hold(necrosis_rt_display_int(t47));
  necrosis_rt_vec_push_bits(t45, (uintptr_t)t48);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[13]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 12,
      "\072\040\164\145\155\160\157\162\141\162\171\040"};
    t49 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t45, (uintptr_t)t49);
  t50 = l3;
  t51 = necrosis_bootstrap_hold(necrosis_rt_display_int(t50));
  necrosis_rt_vec_push_bits(t45, (uintptr_t)t51);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[32]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 31,
      "\040\151\163\040\156\157\164\040\141\166\141\151\154\141\142\154\145\040\157\156\040\145\166\145\162\171\040\160\141\164\150"};
    t52 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t45, (uintptr_t)t52);
  t53 = necrosis_bootstrap_hold(necrosis_rt_format_join(t45));
  necrosis_rt_release(t45);
  necrosis_rt_panic(t53);
b14: ;
  t54 = l2;
  t55 = t54 + UINT64_C(3);
  l2 = t55;
  goto b1;
}
extern int64_t necrosis_bootstrap_import_91(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_borrow_index");
static uint64_t necrosis_bootstrap_rite_91(void) {
  return (uint64_t)necrosis_bootstrap_import_91();
}
extern int64_t necrosis_bootstrap_import_92(int64_t, int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_borrow_begin");
static uint64_t necrosis_bootstrap_rite_92(uint64_t l0, uint64_t l1) {
  return (uint64_t)necrosis_bootstrap_import_92(necrosis_bootstrap_signed_value(l0), necrosis_bootstrap_signed_value(l1));
}
extern int64_t necrosis_bootstrap_import_93(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_borrow_call");
static uint64_t necrosis_bootstrap_rite_93(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_93(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_94(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_borrow_argument");
static uint64_t necrosis_bootstrap_rite_94(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_94(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_95(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_borrow_next");
static uint64_t necrosis_bootstrap_rite_95(void) {
  return (uint64_t)necrosis_bootstrap_import_95();
}
extern int64_t necrosis_bootstrap_import_96(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_switch_keys");
static uint64_t necrosis_bootstrap_rite_96(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_96(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_97(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_string_valid");
static uint64_t necrosis_bootstrap_rite_97(void) {
  return (uint64_t)necrosis_bootstrap_import_97();
}
extern int64_t necrosis_bootstrap_import_98(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_emit_requested");
static uint64_t necrosis_bootstrap_rite_98(void) {
  return (uint64_t)necrosis_bootstrap_import_98();
}
extern int64_t necrosis_bootstrap_import_99(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_emit_begin");
static uint64_t necrosis_bootstrap_rite_99(void) {
  return (uint64_t)necrosis_bootstrap_import_99();
}
extern int64_t necrosis_bootstrap_import_100(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_capture_import_name");
static uint64_t necrosis_bootstrap_rite_100(void) {
  return (uint64_t)necrosis_bootstrap_import_100();
}
extern int64_t necrosis_bootstrap_import_101(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_valid_export_name");
static uint64_t necrosis_bootstrap_rite_101(void) {
  return (uint64_t)necrosis_bootstrap_import_101();
}
extern int64_t necrosis_bootstrap_import_102(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_index_export");
static uint64_t necrosis_bootstrap_rite_102(void) {
  return (uint64_t)necrosis_bootstrap_import_102();
}
extern int64_t necrosis_bootstrap_import_103(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_unique_exports");
static uint64_t necrosis_bootstrap_rite_103(void) {
  return (uint64_t)necrosis_bootstrap_import_103();
}
extern int64_t necrosis_bootstrap_import_104(int64_t, int64_t, int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_emit_export");
static uint64_t necrosis_bootstrap_rite_104(uint64_t l0, uint64_t l1, uint64_t l2) {
  return (uint64_t)necrosis_bootstrap_import_104(necrosis_bootstrap_signed_value(l0), necrosis_bootstrap_signed_value(l1), necrosis_bootstrap_signed_value(l2));
}
extern int64_t necrosis_bootstrap_import_105(int64_t, int64_t, int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_emit_import");
static uint64_t necrosis_bootstrap_rite_105(uint64_t l0, uint64_t l1, uint64_t l2) {
  return (uint64_t)necrosis_bootstrap_import_105(necrosis_bootstrap_signed_value(l0), necrosis_bootstrap_signed_value(l1), necrosis_bootstrap_signed_value(l2));
}
extern int64_t necrosis_bootstrap_import_106(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_emit_entry_name");
static uint64_t necrosis_bootstrap_rite_106(void) {
  return (uint64_t)necrosis_bootstrap_import_106();
}
extern int64_t necrosis_bootstrap_import_107(int64_t, int64_t, int64_t, int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_emit_rite");
static uint64_t necrosis_bootstrap_rite_107(uint64_t l0, uint64_t l1, uint64_t l2, uint64_t l3) {
  return (uint64_t)necrosis_bootstrap_import_107(necrosis_bootstrap_signed_value(l0), necrosis_bootstrap_signed_value(l1), necrosis_bootstrap_signed_value(l2), necrosis_bootstrap_signed_value(l3));
}
extern void necrosis_bootstrap_import_108(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_emit_block");
static void necrosis_bootstrap_rite_108(uint64_t l0) {
  necrosis_bootstrap_import_108(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_109(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_emit_instruction");
static uint64_t necrosis_bootstrap_rite_109(void) {
  return (uint64_t)necrosis_bootstrap_import_109();
}
extern int64_t necrosis_bootstrap_import_110(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_emit_terminator");
static uint64_t necrosis_bootstrap_rite_110(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_110(necrosis_bootstrap_signed_value(l0));
}
extern void necrosis_bootstrap_import_111(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_emit_end_rite");
static void necrosis_bootstrap_rite_111(void) {
  necrosis_bootstrap_import_111();
}
extern int64_t necrosis_bootstrap_import_112(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_emit_finish");
static uint64_t necrosis_bootstrap_rite_112(void) {
  return (uint64_t)necrosis_bootstrap_import_112();
}
extern void necrosis_bootstrap_import_113(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_flow_close");
static void necrosis_bootstrap_rite_113(void) {
  necrosis_bootstrap_import_113();
}
extern int64_t necrosis_bootstrap_import_114(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_next_line");
static uint64_t necrosis_bootstrap_rite_114(void) {
  return (uint64_t)necrosis_bootstrap_import_114();
}
extern int64_t necrosis_bootstrap_import_115(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_field_count");
static uint64_t necrosis_bootstrap_rite_115(void) {
  return (uint64_t)necrosis_bootstrap_import_115();
}
extern int64_t necrosis_bootstrap_import_116(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_keyword");
static uint64_t necrosis_bootstrap_rite_116(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_116(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_117(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_colons");
static uint64_t necrosis_bootstrap_rite_117(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_117(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_118(int64_t, int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_parse_int");
static uint64_t necrosis_bootstrap_rite_118(uint64_t l0, uint64_t l1) {
  return (uint64_t)necrosis_bootstrap_import_118(necrosis_bootstrap_signed_value(l0), necrosis_bootstrap_signed_value(l1));
}
extern int64_t necrosis_bootstrap_import_119(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_integer");
static uint64_t necrosis_bootstrap_rite_119(void) {
  return (uint64_t)necrosis_bootstrap_import_119();
}
extern int64_t necrosis_bootstrap_import_120(int64_t, int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_slot_reset");
static uint64_t necrosis_bootstrap_rite_120(uint64_t l0, uint64_t l1) {
  return (uint64_t)necrosis_bootstrap_import_120(necrosis_bootstrap_signed_value(l0), necrosis_bootstrap_signed_value(l1));
}
extern int64_t necrosis_bootstrap_import_121(int64_t, int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_slot_get");
static uint64_t necrosis_bootstrap_rite_121(uint64_t l0, uint64_t l1) {
  return (uint64_t)necrosis_bootstrap_import_121(necrosis_bootstrap_signed_value(l0), necrosis_bootstrap_signed_value(l1));
}
extern int64_t necrosis_bootstrap_import_122(int64_t, int64_t, int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_slot_set");
static uint64_t necrosis_bootstrap_rite_122(uint64_t l0, uint64_t l1, uint64_t l2) {
  return (uint64_t)necrosis_bootstrap_import_122(necrosis_bootstrap_signed_value(l0), necrosis_bootstrap_signed_value(l1), necrosis_bootstrap_signed_value(l2));
}
extern int64_t necrosis_bootstrap_import_123(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_tissue");
static uint64_t necrosis_bootstrap_rite_123(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_123(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_124(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_referent");
static uint64_t necrosis_bootstrap_rite_124(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_124(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_125(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_reference_for");
static uint64_t necrosis_bootstrap_rite_125(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_125(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_126(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_owned_payload");
static uint64_t necrosis_bootstrap_rite_126(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_126(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_127(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_counted");
static uint64_t necrosis_bootstrap_rite_127(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_127(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_128(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_operand");
static uint64_t necrosis_bootstrap_rite_128(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_128(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_129(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_through");
static uint64_t necrosis_bootstrap_rite_129(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_129(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_130(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_prepare_input");
static uint64_t necrosis_bootstrap_rite_130(void) {
  return (uint64_t)necrosis_bootstrap_import_130();
}
extern int64_t necrosis_bootstrap_import_131(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_replay_input");
static uint64_t necrosis_bootstrap_rite_131(void) {
  return (uint64_t)necrosis_bootstrap_import_131();
}
extern void necrosis_bootstrap_import_132(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_close_input");
static void necrosis_bootstrap_rite_132(void) {
  necrosis_bootstrap_import_132();
}
extern int64_t necrosis_bootstrap_import_133(int64_t, int64_t, int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_add_signature");
static uint64_t necrosis_bootstrap_rite_133(uint64_t l0, uint64_t l1, uint64_t l2) {
  return (uint64_t)necrosis_bootstrap_import_133(necrosis_bootstrap_signed_value(l0), necrosis_bootstrap_signed_value(l1), necrosis_bootstrap_signed_value(l2));
}
extern int64_t necrosis_bootstrap_import_134(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_sort_signatures");
static uint64_t necrosis_bootstrap_rite_134(void) {
  return (uint64_t)necrosis_bootstrap_import_134();
}
extern int64_t necrosis_bootstrap_import_135(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_record_op");
static uint64_t necrosis_bootstrap_rite_135(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_135(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_136(int64_t, int64_t, int64_t, int64_t, int64_t, int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_check_intrinsic");
static uint64_t necrosis_bootstrap_rite_136(uint64_t l0, uint64_t l1, uint64_t l2, uint64_t l3, uint64_t l4, uint64_t l5) {
  return (uint64_t)necrosis_bootstrap_import_136(necrosis_bootstrap_signed_value(l0), necrosis_bootstrap_signed_value(l1), necrosis_bootstrap_signed_value(l2), necrosis_bootstrap_signed_value(l3), necrosis_bootstrap_signed_value(l4), necrosis_bootstrap_signed_value(l5));
}
extern int64_t necrosis_bootstrap_import_137(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_rite_callee");
static uint64_t necrosis_bootstrap_rite_137(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_137(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_138(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_select_signature");
static uint64_t necrosis_bootstrap_rite_138(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_138(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_139(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_signature_tag");
static uint64_t necrosis_bootstrap_rite_139(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_139(necrosis_bootstrap_signed_value(l0));
}
static uint64_t necrosis_bootstrap_rite_189(uint64_t l0, uint64_t l1) {
  uint64_t l2;
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  void * t6;
  void * t7;
  uint64_t t8;
  void * t9;
  void * t10;
  void * t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t t24;
  uint64_t t25;
  void * t26;
  void * t27;
  uint64_t t28;
  void * t29;
  void * t30;
  void * t31;
  uint64_t t32;
  uint64_t t33;
  uint64_t t34;
  t0 = necrosis_bootstrap_rite_115();
  t1 = t0 - UINT64_C(1);
  l2 = t1;
  t2 = l0;
  t3 = l2;
  t4 = necrosis_bootstrap_rite_120(t2, t3);
  t5 = t4 == UINT64_C(0);
  if (t5) goto b1; else goto b2;
b1: ;
  t6 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t7 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t6, (uintptr_t)t7);
  t8 = l1;
  t9 = necrosis_bootstrap_hold(necrosis_rt_display_int(t8));
  necrosis_rt_vec_push_bits(t6, (uintptr_t)t9);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[32]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 31,
      "\072\040\143\157\165\154\144\040\156\157\164\040\141\154\154\157\143\141\164\145\040\163\154\157\164\040\164\141\142\154\145"};
    t10 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t6, (uintptr_t)t10);
  t11 = necrosis_bootstrap_hold(necrosis_rt_format_join(t6));
  necrosis_rt_release(t6);
  necrosis_rt_panic(t11);
b2: ;
  t12 = l2;
  l3 = UINT64_C(0);
  goto b3;
b3: ;
  t13 = l3;
  t14 = necrosis_bootstrap_signed_value(t13) < necrosis_bootstrap_signed_value(t12);
  if (t14) goto b4; else goto b5;
b4: ;
  t15 = l3;
  t16 = t15 + UINT64_C(1);
  t17 = necrosis_bootstrap_rite_123(t16);
  l4 = t17;
  t18 = l4;
  t19 = necrosis_bootstrap_signed_value(t18) <= necrosis_bootstrap_signed_value(UINT64_C(1));
  if (t19) goto b7; else goto b6;
b5: ;
  t34 = l2;
  return t34;
b6: ;
  t20 = l0;
  t21 = l3;
  t22 = l4;
  t23 = necrosis_bootstrap_rite_122(t20, t21, t22);
  t24 = t23 == UINT64_C(0);
  l5 = t24;
  goto b8;
b7: ;
  l5 = 1;
  goto b8;
b8: ;
  t25 = l5;
  if (t25) goto b9; else goto b10;
b9: ;
  t26 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t27 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t26, (uintptr_t)t27);
  t28 = l1;
  t29 = necrosis_bootstrap_hold(necrosis_rt_display_int(t28));
  necrosis_rt_vec_push_bits(t26, (uintptr_t)t29);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[22]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 21,
      "\072\040\151\156\166\141\154\151\144\040\163\154\157\164\040\164\151\163\163\165\145"};
    t30 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t26, (uintptr_t)t30);
  t31 = necrosis_bootstrap_hold(necrosis_rt_format_join(t26));
  necrosis_rt_release(t26);
  necrosis_rt_panic(t31);
b10: ;
  t32 = l3;
  t33 = t32 + UINT64_C(1);
  l3 = t33;
  goto b3;
}
static uint64_t necrosis_bootstrap_rite_190(uint64_t l0, uint64_t l1, uint64_t l2) {
  uint64_t l3;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  void * t5;
  void * t6;
  uint64_t t7;
  void * t8;
  void * t9;
  void * t10;
  uint64_t t11;
  t0 = l0;
  t1 = l1;
  t2 = necrosis_bootstrap_rite_121(t0, t1);
  l3 = t2;
  t3 = l3;
  t4 = necrosis_bootstrap_signed_value(t3) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t4) goto b1; else goto b2;
b1: ;
  t5 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t6 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t5, (uintptr_t)t6);
  t7 = l2;
  t8 = necrosis_bootstrap_hold(necrosis_rt_display_int(t7));
  necrosis_rt_vec_push_bits(t5, (uintptr_t)t8);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[26]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 25,
      "\072\040\163\154\157\164\040\151\156\144\145\170\040\157\165\164\040\157\146\040\162\141\156\147\145"};
    t9 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t5, (uintptr_t)t9);
  t10 = necrosis_bootstrap_hold(necrosis_rt_format_join(t5));
  necrosis_rt_release(t5);
  necrosis_rt_panic(t10);
b2: ;
  t11 = l3;
  return t11;
}
static uint64_t necrosis_bootstrap_rite_191(uint64_t l0, uint64_t l1) {
  uint64_t l2;
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  void * t22;
  void * t23;
  uint64_t t24;
  void * t25;
  void * t26;
  void * t27;
  uint64_t t28;
  t0 = l0;
  t1 = necrosis_bootstrap_rite_128(t0);
  l2 = t1;
  t2 = l2;
  t3 = necrosis_bootstrap_signed_value(t2) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t3) goto b1; else goto b2;
b1: ;
  t4 = necrosis_bootstrap_rite_119();
  l3 = t4;
  t5 = l3;
  t6 = l1;
  t7 = necrosis_bootstrap_rite_190(UINT64_C(1), t5, t6);
  t8 = necrosis_rt_rem(t7, UINT64_C(32768));
  l4 = t8;
  t9 = l4;
  t10 = necrosis_bootstrap_signed_value(t9) > necrosis_bootstrap_signed_value(UINT64_C(6));
  if (t10) goto b3; else goto b4;
b2: ;
  t20 = l2;
  t21 = t20 == UINT64_C(0);
  if (t21) goto b9; else goto b10;
b3: ;
  t11 = l4;
  t12 = necrosis_bootstrap_rite_126(t11);
  t13 = t12 != UINT64_C(0);
  l5 = t13;
  goto b5;
b4: ;
  l5 = 0;
  goto b5;
b5: ;
  t14 = l5;
  if (t14) goto b6; else goto b7;
b6: ;
  t15 = l3;
  t16 = l1;
  necrosis_bootstrap_rite_32(t15, t16);
  goto b8;
b7: ;
  t17 = l3;
  t18 = l1;
  necrosis_bootstrap_rite_26(t17, t18);
  goto b8;
b8: ;
  t19 = l4;
  return t19;
b9: ;
  t22 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t23 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t22, (uintptr_t)t23);
  t24 = l1;
  t25 = necrosis_bootstrap_hold(necrosis_rt_display_int(t24));
  necrosis_rt_vec_push_bits(t22, (uintptr_t)t25);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[18]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 17,
      "\072\040\151\156\166\141\154\151\144\040\157\160\145\162\141\156\144"};
    t26 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t22, (uintptr_t)t26);
  t27 = necrosis_bootstrap_hold(necrosis_rt_format_join(t22));
  necrosis_rt_release(t22);
  necrosis_rt_panic(t27);
b10: ;
  t28 = l2;
  return t28;
}
static void necrosis_bootstrap_rite_192(uint64_t l0, uint64_t l1, uint64_t l2) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  void * t3;
  void * t4;
  uint64_t t5;
  void * t6;
  void * t7;
  void * t8;
  t0 = l0;
  t1 = l1;
  t2 = t0 != t1;
  if (t2) goto b1; else goto b2;
b1: ;
  t3 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t4 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t3, (uintptr_t)t4);
  t5 = l2;
  t6 = necrosis_bootstrap_hold(necrosis_rt_display_int(t5));
  necrosis_rt_vec_push_bits(t3, (uintptr_t)t6);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[34]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 33,
      "\072\040\157\160\145\162\141\156\144\040\157\162\040\163\154\157\164\040\164\151\163\163\165\145\040\155\151\163\155\141\164\143"
      "\150"};
    t7 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t3, (uintptr_t)t7);
  t8 = necrosis_bootstrap_hold(necrosis_rt_format_join(t3));
  necrosis_rt_release(t3);
  necrosis_rt_panic(t8);
b2: ;
  return;
}
static void necrosis_bootstrap_rite_193(uint64_t l0, uint64_t l1, uint64_t * l2) {
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  void * t8;
  void * t9;
  uint64_t t10;
  void * t11;
  void * t12;
  void * t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t t24;
  uint64_t t25;
  uint64_t t26;
  uint64_t t27;
  uint64_t t28;
  uint64_t t29;
  uint64_t t30;
  uint64_t t31;
  uint64_t t32;
  void * t33;
  void * t34;
  uint64_t t35;
  void * t36;
  void * t37;
  void * t38;
  uint64_t * t39;
  uint64_t t40;
  uint64_t t41;
  uint64_t * t42;
  t0 = UINT64_C(0) - UINT64_C(1);
  t1 = l1;
  t2 = necrosis_bootstrap_rite_199(UINT64_C(3), t0, t1);
  l3 = t2;
  t3 = l3;
  t4 = l1;
  t5 = necrosis_bootstrap_rite_190(UINT64_C(1), t3, t4);
  l4 = t5;
  t6 = l4;
  t7 = necrosis_bootstrap_signed_value(t6) >= necrosis_bootstrap_signed_value(UINT64_C(32768));
  if (t7) goto b1; else goto b2;
b1: ;
  t8 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t9 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t8, (uintptr_t)t9);
  t10 = l1;
  t11 = necrosis_bootstrap_hold(necrosis_rt_display_int(t10));
  necrosis_rt_vec_push_bits(t8, (uintptr_t)t11);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[35]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 34,
      "\072\040\164\145\155\160\157\162\141\162\171\040\144\145\146\151\156\145\144\040\155\157\162\145\040\164\150\141\156\040\157\156"
      "\143\145"};
    t12 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t8, (uintptr_t)t12);
  t13 = necrosis_bootstrap_hold(necrosis_rt_format_join(t8));
  necrosis_rt_release(t8);
  necrosis_rt_panic(t13);
b2: ;
  t14 = l0;
  t15 = t14 != UINT64_C(0);
  if (t15) goto b3; else goto b4;
b3: ;
  t16 = l4;
  t17 = l0;
  t18 = l1;
  necrosis_bootstrap_rite_192(t16, t17, t18);
  goto b5;
b4: ;
  goto b5;
b5: ;
  t19 = l4;
  t20 = necrosis_bootstrap_signed_value(t19) > necrosis_bootstrap_signed_value(UINT64_C(6));
  if (t20) goto b6; else goto b7;
b6: ;
  t21 = l4;
  t22 = necrosis_bootstrap_rite_126(t21);
  t23 = t22 != UINT64_C(0);
  l5 = t23;
  goto b8;
b7: ;
  l5 = 0;
  goto b8;
b8: ;
  t24 = l5;
  if (t24) goto b9; else goto b10;
b9: ;
  t25 = l3;
  necrosis_bootstrap_rite_33(t25);
  goto b11;
b10: ;
  t26 = l3;
  t27 = l1;
  necrosis_bootstrap_rite_27(t26, t27);
  goto b11;
b11: ;
  t28 = l3;
  t29 = l4;
  t30 = t29 + UINT64_C(32768);
  t31 = necrosis_bootstrap_rite_122(UINT64_C(1), t28, t30);
  t32 = t31 == UINT64_C(0);
  if (t32) goto b12; else goto b13;
b12: ;
  t33 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t34 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t33, (uintptr_t)t34);
  t35 = l1;
  t36 = necrosis_bootstrap_hold(necrosis_rt_display_int(t35));
  necrosis_rt_vec_push_bits(t33, (uintptr_t)t36);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[29]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 28,
      "\072\040\143\157\165\154\144\040\156\157\164\040\162\145\143\157\162\144\040\164\145\155\160\157\162\141\162\171"};
    t37 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t33, (uintptr_t)t37);
  t38 = necrosis_bootstrap_hold(necrosis_rt_format_join(t33));
  necrosis_rt_release(t33);
  necrosis_rt_panic(t38);
b13: ;
  t39 = l2;
  t40 = *t39;
  t41 = t40 - UINT64_C(1);
  t42 = l2;
  *t42 = t41;
  return;
}
static uint64_t necrosis_bootstrap_rite_194(uint64_t l0) {
  uint64_t l1;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  t0 = l0;
  t1 = t0 == UINT64_C(2);
  if (t1) goto b2; else goto b1;
b1: ;
  t2 = l0;
  t3 = t2 == UINT64_C(4);
  l1 = t3;
  goto b3;
b2: ;
  l1 = 1;
  goto b3;
b3: ;
  t4 = l1;
  return t4;
}
static uint64_t necrosis_bootstrap_rite_195(uint64_t l0, uint64_t l1) {
  uint64_t l2;
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t l6;
  uint64_t l7;
  uint64_t l8;
  uint64_t l9;
  uint64_t l10;
  uint64_t l11;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t t24;
  uint64_t t25;
  uint64_t t26;
  uint64_t t27;
  uint64_t t28;
  uint64_t t29;
  uint64_t t30;
  uint64_t t31;
  uint64_t t32;
  uint64_t t33;
  uint64_t t34;
  uint64_t t35;
  uint64_t t36;
  uint64_t t37;
  uint64_t t38;
  uint64_t t39;
  uint64_t t40;
  uint64_t t41;
  void * t42;
  void * t43;
  uint64_t t44;
  void * t45;
  void * t46;
  void * t47;
  t0 = l1;
  t1 = necrosis_bootstrap_rite_191(UINT64_C(4), t0);
  l2 = t1;
  t2 = l2;
  t3 = l1;
  t4 = necrosis_bootstrap_rite_191(UINT64_C(5), t3);
  t5 = l1;
  necrosis_bootstrap_rite_192(t2, t4, t5);
  t6 = l0;
  t7 = t6 == UINT64_C(17);
  if (t7) goto b1; else goto b2;
b1: ;
  t8 = l2;
  t9 = necrosis_bootstrap_rite_194(t8);
  l3 = t9;
  goto b3;
b2: ;
  l3 = 0;
  goto b3;
b3: ;
  t10 = l3;
  if (t10) goto b4; else goto b5;
b4: ;
  t11 = l2;
  return t11;
b5: ;
  t12 = l0;
  t13 = t12 == UINT64_C(36);
  if (t13) goto b6; else goto b7;
b6: ;
  t14 = l2;
  t15 = t14 == UINT64_C(2);
  l4 = t15;
  goto b8;
b7: ;
  l4 = 0;
  goto b8;
b8: ;
  t16 = l4;
  if (t16) goto b9; else goto b10;
b9: ;
  return UINT64_C(2);
b10: ;
  t17 = l0;
  t18 = t17 == UINT64_C(27);
  if (t18) goto b11; else goto b12;
b11: ;
  t19 = l2;
  t20 = necrosis_bootstrap_rite_194(t19);
  if (t20) goto b15; else goto b14;
b12: ;
  l5 = 0;
  goto b13;
b13: ;
  t27 = l5;
  if (t27) goto b20; else goto b21;
b14: ;
  t21 = l2;
  t22 = t21 == UINT64_C(5);
  l6 = t22;
  goto b16;
b15: ;
  l6 = 1;
  goto b16;
b16: ;
  t23 = l6;
  if (t23) goto b18; else goto b17;
b17: ;
  t24 = l2;
  t25 = t24 == UINT64_C(6);
  l7 = t25;
  goto b19;
b18: ;
  l7 = 1;
  goto b19;
b19: ;
  t26 = l7;
  l5 = t26;
  goto b13;
b20: ;
  return UINT64_C(3);
b21: ;
  t28 = l0;
  t29 = t28 == UINT64_C(28);
  if (t29) goto b22; else goto b23;
b22: ;
  t30 = l2;
  t31 = necrosis_bootstrap_rite_194(t30);
  if (t31) goto b26; else goto b25;
b23: ;
  l8 = 0;
  goto b24;
b24: ;
  t41 = l8;
  if (t41) goto b34; else goto b35;
b25: ;
  t32 = l2;
  t33 = t32 == UINT64_C(5);
  l9 = t33;
  goto b27;
b26: ;
  l9 = 1;
  goto b27;
b27: ;
  t34 = l9;
  if (t34) goto b29; else goto b28;
b28: ;
  t35 = l2;
  t36 = t35 == UINT64_C(3);
  l10 = t36;
  goto b30;
b29: ;
  l10 = 1;
  goto b30;
b30: ;
  t37 = l10;
  if (t37) goto b32; else goto b31;
b31: ;
  t38 = l2;
  t39 = t38 == UINT64_C(6);
  l11 = t39;
  goto b33;
b32: ;
  l11 = 1;
  goto b33;
b33: ;
  t40 = l11;
  l8 = t40;
  goto b24;
b34: ;
  return UINT64_C(3);
b35: ;
  t42 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t43 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t42, (uintptr_t)t43);
  t44 = l1;
  t45 = necrosis_bootstrap_hold(necrosis_rt_display_int(t44));
  necrosis_rt_vec_push_bits(t42, (uintptr_t)t45);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[32]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 31,
      "\072\040\151\156\166\141\154\151\144\040\142\151\156\141\162\171\040\157\160\145\162\141\156\144\040\164\151\163\163\165\145"};
    t46 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t42, (uintptr_t)t46);
  t47 = necrosis_bootstrap_hold(necrosis_rt_format_join(t42));
  necrosis_rt_release(t42);
  necrosis_rt_panic(t47);
}
static uint64_t necrosis_bootstrap_rite_196(uint64_t * l0) {
  uint64_t l1;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t * t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t * t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  void * t10;
  void * t11;
  uint64_t * t12;
  uint64_t t13;
  void * t14;
  void * t15;
  void * t16;
  uint64_t t17;
  uint64_t t18;
  void * t19;
  void * t20;
  uint64_t * t21;
  uint64_t t22;
  void * t23;
  void * t24;
  void * t25;
  uint64_t t26;
  uint64_t t27;
  uint64_t t28;
  goto b1;
b1: ;
  if (1) goto b2; else goto b3;
b2: ;
  t0 = necrosis_bootstrap_rite_114();
  l1 = t0;
  t1 = l1;
  t2 = t1 == UINT64_C(0);
  if (t2) goto b4; else goto b5;
b3: ;
  return UINT64_C(0);
b4: ;
  return UINT64_C(0);
b5: ;
  t3 = l0;
  t4 = *t3;
  t5 = t4 + UINT64_C(1);
  t6 = l0;
  *t6 = t5;
  t7 = l1;
  t8 = UINT64_C(0) - UINT64_C(2);
  t9 = t7 == t8;
  if (t9) goto b6; else goto b7;
b6: ;
  t10 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t11 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t10, (uintptr_t)t11);
  t12 = l0;
  t13 = *t12;
  t14 = necrosis_bootstrap_hold(necrosis_rt_display_int(t13));
  necrosis_rt_vec_push_bits(t10, (uintptr_t)t14);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[28]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 27,
      "\072\040\151\156\166\141\154\151\144\040\125\124\106\055\070\040\157\162\040\116\125\114\040\142\171\164\145"};
    t15 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t10, (uintptr_t)t15);
  t16 = necrosis_bootstrap_hold(necrosis_rt_format_join(t10));
  necrosis_rt_release(t10);
  necrosis_rt_panic(t16);
b7: ;
  t17 = l1;
  t18 = necrosis_bootstrap_signed_value(t17) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t18) goto b8; else goto b9;
b8: ;
  t19 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t20 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t19, (uintptr_t)t20);
  t21 = l0;
  t22 = *t21;
  t23 = necrosis_bootstrap_hold(necrosis_rt_display_int(t22));
  necrosis_rt_vec_push_bits(t19, (uintptr_t)t23);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[23]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 22,
      "\072\040\143\157\165\154\144\040\156\157\164\040\162\145\141\144\040\151\156\160\165\164"};
    t24 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t19, (uintptr_t)t24);
  t25 = necrosis_bootstrap_hold(necrosis_rt_format_join(t19));
  necrosis_rt_release(t19);
  necrosis_rt_panic(t25);
b9: ;
  t26 = necrosis_bootstrap_rite_115();
  t27 = t26 != UINT64_C(0);
  if (t27) goto b10; else goto b11;
b10: ;
  t28 = necrosis_bootstrap_rite_116(UINT64_C(0));
  return t28;
b11: ;
  goto b1;
}
static uint64_t necrosis_bootstrap_rite_197(uint64_t * l0) {
  uint64_t l1;
  uint64_t * t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  void * t4;
  void * t5;
  uint64_t * t6;
  uint64_t t7;
  uint64_t t8;
  void * t9;
  void * t10;
  void * t11;
  uint64_t t12;
  t0 = l0;
  t1 = necrosis_bootstrap_rite_196(t0);
  l1 = t1;
  t2 = necrosis_bootstrap_rite_115();
  t3 = t2 == UINT64_C(0);
  if (t3) goto b1; else goto b2;
b1: ;
  t4 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t5 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t4, (uintptr_t)t5);
  t6 = l0;
  t7 = *t6;
  t8 = t7 + UINT64_C(1);
  t9 = necrosis_bootstrap_hold(necrosis_rt_display_int(t8));
  necrosis_rt_vec_push_bits(t4, (uintptr_t)t9);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[24]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 23,
      "\072\040\165\156\145\170\160\145\143\164\145\144\040\145\156\144\040\157\146\040\115\111\122"};
    t10 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t4, (uintptr_t)t10);
  t11 = necrosis_bootstrap_hold(necrosis_rt_format_join(t4));
  necrosis_rt_release(t4);
  necrosis_rt_panic(t11);
b2: ;
  t12 = l1;
  return t12;
}
static uint64_t necrosis_bootstrap_rite_198(uint64_t l0, uint64_t l1, uint64_t l2) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  void * t4;
  void * t5;
  uint64_t t6;
  void * t7;
  void * t8;
  void * t9;
  uint64_t t10;
  t0 = l0;
  t1 = l1;
  t2 = necrosis_bootstrap_rite_118(t0, t1);
  t3 = t2 == UINT64_C(0);
  if (t3) goto b1; else goto b2;
b1: ;
  t4 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t5 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t4, (uintptr_t)t5);
  t6 = l2;
  t7 = necrosis_bootstrap_hold(necrosis_rt_display_int(t6));
  necrosis_rt_vec_push_bits(t4, (uintptr_t)t7);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[18]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 17,
      "\072\040\151\156\166\141\154\151\144\040\151\156\164\145\147\145\162"};
    t8 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t4, (uintptr_t)t8);
  t9 = necrosis_bootstrap_hold(necrosis_rt_format_join(t4));
  necrosis_rt_release(t4);
  necrosis_rt_panic(t9);
b2: ;
  t10 = necrosis_bootstrap_rite_119();
  return t10;
}
static uint64_t necrosis_bootstrap_rite_199(uint64_t l0, uint64_t l1, uint64_t l2) {
  uint64_t l3;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  void * t6;
  void * t7;
  uint64_t t8;
  void * t9;
  void * t10;
  void * t11;
  uint64_t t12;
  t0 = l0;
  t1 = l1;
  t2 = l2;
  t3 = necrosis_bootstrap_rite_198(t0, t1, t2);
  l3 = t3;
  t4 = l3;
  t5 = necrosis_bootstrap_signed_value(t4) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t5) goto b1; else goto b2;
b1: ;
  t6 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t7 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t6, (uintptr_t)t7);
  t8 = l2;
  t9 = necrosis_bootstrap_hold(necrosis_rt_display_int(t8));
  necrosis_rt_vec_push_bits(t6, (uintptr_t)t9);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[33]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 32,
      "\072\040\145\170\160\145\143\164\145\144\040\141\040\156\157\156\156\145\147\141\164\151\166\145\040\151\156\164\145\147\145\162"};
    t10 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t6, (uintptr_t)t10);
  t11 = necrosis_bootstrap_hold(necrosis_rt_format_join(t6));
  necrosis_rt_release(t6);
  necrosis_rt_panic(t11);
b2: ;
  t12 = l3;
  return t12;
}
static void necrosis_bootstrap_rite_200(uint64_t l0, uint64_t l1) {
  uint64_t l2;
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t l6;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  void * t3;
  void * t4;
  uint64_t t5;
  void * t6;
  void * t7;
  void * t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t t24;
  uint64_t t25;
  uint64_t t26;
  void * t27;
  void * t28;
  uint64_t t29;
  void * t30;
  void * t31;
  void * t32;
  t0 = l0;
  t1 = necrosis_bootstrap_rite_117(t0);
  t2 = t1 != UINT64_C(2);
  if (t2) goto b1; else goto b2;
b1: ;
  t3 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t4 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t3, (uintptr_t)t4);
  t5 = l1;
  t6 = necrosis_bootstrap_hold(necrosis_rt_display_int(t5));
  necrosis_rt_vec_push_bits(t3, (uintptr_t)t6);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[26]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 25,
      "\072\040\145\170\160\145\143\164\145\144\040\146\151\154\145\072\163\164\141\162\164\072\145\156\144"};
    t7 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t3, (uintptr_t)t7);
  t8 = necrosis_bootstrap_hold(necrosis_rt_format_join(t3));
  necrosis_rt_release(t3);
  necrosis_rt_panic(t8);
b2: ;
  t9 = l0;
  t10 = l1;
  t11 = necrosis_bootstrap_rite_199(t9, UINT64_C(0), t10);
  l2 = t11;
  t12 = l0;
  t13 = l1;
  t14 = necrosis_bootstrap_rite_199(t12, UINT64_C(1), t13);
  l3 = t14;
  t15 = l0;
  t16 = l1;
  t17 = necrosis_bootstrap_rite_199(t15, UINT64_C(2), t16);
  l4 = t17;
  t18 = l2;
  t19 = necrosis_bootstrap_signed_value(t18) > necrosis_bootstrap_signed_value(UINT64_C(4294967295));
  if (t19) goto b4; else goto b3;
b3: ;
  t20 = l3;
  t21 = l4;
  t22 = necrosis_bootstrap_signed_value(t20) > necrosis_bootstrap_signed_value(t21);
  l5 = t22;
  goto b5;
b4: ;
  l5 = 1;
  goto b5;
b5: ;
  t23 = l5;
  if (t23) goto b7; else goto b6;
b6: ;
  t24 = l4;
  t25 = necrosis_bootstrap_signed_value(t24) > necrosis_bootstrap_signed_value(UINT64_C(4294967295));
  l6 = t25;
  goto b8;
b7: ;
  l6 = 1;
  goto b8;
b8: ;
  t26 = l6;
  if (t26) goto b9; else goto b10;
b9: ;
  t27 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t28 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t27, (uintptr_t)t28);
  t29 = l1;
  t30 = necrosis_bootstrap_hold(necrosis_rt_display_int(t29));
  necrosis_rt_vec_push_bits(t27, (uintptr_t)t30);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[22]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 21,
      "\072\040\151\156\166\141\154\151\144\040\163\157\165\162\143\145\040\163\160\141\156"};
    t31 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t27, (uintptr_t)t31);
  t32 = necrosis_bootstrap_hold(necrosis_rt_format_join(t27));
  necrosis_rt_release(t27);
  necrosis_rt_panic(t32);
b10: ;
  return;
}
static uint64_t necrosis_bootstrap_rite_201(uint64_t l0, uint64_t l1) {
  uint64_t l2;
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t l6;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  void * t12;
  void * t13;
  uint64_t t14;
  void * t15;
  void * t16;
  void * t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t t24;
  t0 = necrosis_bootstrap_rite_115();
  l2 = t0;
  t1 = l0;
  t2 = t1 != UINT64_C(2);
  if (t2) goto b2; else goto b1;
b1: ;
  t3 = l2;
  t4 = t3 != UINT64_C(5);
  if (t4) goto b4; else goto b5;
b2: ;
  l3 = 1;
  goto b3;
b3: ;
  t11 = l3;
  if (t11) goto b10; else goto b11;
b4: ;
  t5 = l2;
  t6 = t5 != UINT64_C(6);
  if (t6) goto b8; else goto b7;
b5: ;
  l4 = 0;
  goto b6;
b6: ;
  t10 = l4;
  l3 = t10;
  goto b3;
b7: ;
  t7 = necrosis_bootstrap_rite_116(UINT64_C(5));
  t8 = t7 != UINT64_C(34);
  l5 = t8;
  goto b9;
b8: ;
  l5 = 1;
  goto b9;
b9: ;
  t9 = l5;
  l4 = t9;
  goto b6;
b10: ;
  t12 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t13 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t12, (uintptr_t)t13);
  t14 = l1;
  t15 = necrosis_bootstrap_hold(necrosis_rt_display_int(t14));
  necrosis_rt_vec_push_bits(t12, (uintptr_t)t15);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[23]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 22,
      "\072\040\145\170\160\145\143\164\145\144\040\162\151\164\145\040\150\145\141\144\145\162"};
    t16 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t12, (uintptr_t)t16);
  t17 = necrosis_bootstrap_hold(necrosis_rt_format_join(t12));
  necrosis_rt_release(t12);
  necrosis_rt_panic(t17);
b11: ;
  t18 = UINT64_C(0) - UINT64_C(1);
  t19 = l1;
  t20 = necrosis_bootstrap_rite_199(UINT64_C(1), t18, t19);
  l6 = t20;
  t21 = l1;
  necrosis_bootstrap_rite_200(UINT64_C(4), t21);
  t22 = UINT64_C(0) - UINT64_C(1);
  t23 = l1;
  t24 = necrosis_bootstrap_rite_199(UINT64_C(2), t22, t23);
  return t24;
}
static void necrosis_bootstrap_rite_202(uint64_t l0, uint64_t l1, uint64_t l2) {
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  t0 = l0;
  t1 = necrosis_bootstrap_rite_128(t0);
  t2 = necrosis_bootstrap_signed_value(t1) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t2) goto b1; else goto b2;
b1: ;
  t3 = necrosis_bootstrap_rite_119();
  l3 = t3;
  t4 = l3;
  t5 = l1;
  t6 = necrosis_bootstrap_rite_190(UINT64_C(1), t4, t5);
  t7 = necrosis_rt_rem(t6, UINT64_C(32768));
  l4 = t7;
  t8 = l4;
  t9 = necrosis_bootstrap_signed_value(t8) > necrosis_bootstrap_signed_value(UINT64_C(6));
  if (t9) goto b3; else goto b4;
b2: ;
  goto b9;
b3: ;
  t10 = l4;
  t11 = necrosis_bootstrap_rite_126(t10);
  t12 = t11 != UINT64_C(0);
  l5 = t12;
  goto b5;
b4: ;
  l5 = 0;
  goto b5;
b5: ;
  t13 = l5;
  if (t13) goto b6; else goto b7;
b6: ;
  t14 = l3;
  t15 = l1;
  t16 = l2;
  necrosis_bootstrap_rite_34(t14, t15, t16);
  goto b8;
b7: ;
  goto b8;
b8: ;
  goto b9;
b9: ;
  return;
}
static void necrosis_bootstrap_rite_203(uint64_t l0, uint64_t l1) {
  uint64_t l2;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  t0 = l0;
  l2 = UINT64_C(0);
  goto b1;
b1: ;
  t1 = l2;
  t2 = necrosis_bootstrap_signed_value(t1) < necrosis_bootstrap_signed_value(t0);
  if (t2) goto b2; else goto b3;
b2: ;
  t3 = l2;
  t4 = t3 + UINT64_C(5);
  t5 = l1;
  necrosis_bootstrap_rite_202(t4, t5, 1);
  t6 = l2;
  t7 = t6 + UINT64_C(1);
  l2 = t7;
  goto b1;
b3: ;
  return;
}
static uint64_t necrosis_bootstrap_rite_204(uint64_t l0) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  t0 = necrosis_bootstrap_rite_116(UINT64_C(3));
  t1 = t0 == UINT64_C(30);
  if (t1) goto b1; else goto b2;
b1: ;
  return UINT64_C(1);
b2: ;
  t2 = UINT64_C(0) - UINT64_C(1);
  t3 = l0;
  t4 = necrosis_bootstrap_rite_199(UINT64_C(3), t2, t3);
  t5 = l0;
  t6 = necrosis_bootstrap_rite_190(UINT64_C(1), t4, t5);
  t7 = necrosis_rt_rem(t6, UINT64_C(32768));
  return t7;
}
static uint64_t necrosis_bootstrap_rite_205(uint64_t l0, uint64_t l1) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  t0 = l0;
  t1 = necrosis_bootstrap_rite_115();
  t2 = necrosis_bootstrap_signed_value(t0) >= necrosis_bootstrap_signed_value(t1);
  if (t2) goto b1; else goto b2;
b1: ;
  return UINT64_C(1);
b2: ;
  t3 = l0;
  t4 = l1;
  t5 = necrosis_bootstrap_rite_191(t3, t4);
  return t5;
}
static uint64_t necrosis_bootstrap_rite_206(uint64_t l0, uint64_t l1) {
  uint64_t l2;
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t l6;
  uint64_t l7;
  uint64_t l8;
  uint64_t l9;
  uint64_t l10;
  uint64_t l11;
  uint64_t l12;
  uint64_t l13;
  uint64_t l14;
  uint64_t l15;
  uint64_t t0;
  uint64_t t1;
  void * t2;
  void * t3;
  uint64_t t4;
  void * t5;
  void * t6;
  void * t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  void * t22;
  void * t23;
  uint64_t t24;
  void * t25;
  void * t26;
  void * t27;
  uint64_t t28;
  uint64_t t29;
  uint64_t t30;
  uint64_t t31;
  uint64_t t32;
  uint64_t t33;
  uint64_t t34;
  uint64_t t35;
  uint64_t t36;
  uint64_t t37;
  uint64_t t38;
  uint64_t t39;
  uint64_t t40;
  uint64_t t41;
  uint64_t t42;
  uint64_t t43;
  uint64_t t44;
  uint64_t t45;
  uint64_t t46;
  uint64_t t47;
  uint64_t t48;
  uint64_t t49;
  uint64_t t50;
  uint64_t t51;
  uint64_t t52;
  uint64_t t53;
  uint64_t t54;
  uint64_t t55;
  uint64_t t56;
  uint64_t t57;
  uint64_t t58;
  uint64_t t59;
  uint64_t t60;
  uint64_t t61;
  uint64_t t62;
  uint64_t t63;
  uint64_t t64;
  uint64_t t65;
  uint64_t t66;
  uint64_t t67;
  uint64_t t68;
  uint64_t t69;
  uint64_t t70;
  uint64_t t71;
  uint64_t t72;
  uint64_t t73;
  uint64_t t74;
  uint64_t t75;
  uint64_t t76;
  uint64_t t77;
  uint64_t t78;
  uint64_t t79;
  uint64_t t80;
  uint64_t t81;
  uint64_t t82;
  uint64_t t83;
  uint64_t t84;
  uint64_t t85;
  uint64_t t86;
  uint64_t t87;
  uint64_t t88;
  t0 = necrosis_bootstrap_rite_115();
  t1 = necrosis_bootstrap_signed_value(t0) > necrosis_bootstrap_signed_value(UINT64_C(8));
  if (t1) goto b1; else goto b2;
b1: ;
  t2 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t3 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t2, (uintptr_t)t3);
  t4 = l0;
  t5 = necrosis_bootstrap_hold(necrosis_rt_display_int(t4));
  necrosis_rt_vec_push_bits(t2, (uintptr_t)t5);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[33]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 32,
      "\072\040\167\162\157\156\147\040\151\156\164\162\151\156\163\151\143\040\141\162\147\165\155\145\156\164\040\143\157\165\156\164"};
    t6 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t2, (uintptr_t)t6);
  t7 = necrosis_bootstrap_hold(necrosis_rt_format_join(t2));
  necrosis_rt_release(t2);
  necrosis_rt_panic(t7);
b2: ;
  t8 = l0;
  t9 = necrosis_bootstrap_rite_204(t8);
  l2 = t9;
  t10 = l0;
  t11 = necrosis_bootstrap_rite_205(UINT64_C(5), t10);
  l3 = t11;
  t12 = l0;
  t13 = necrosis_bootstrap_rite_205(UINT64_C(6), t12);
  l4 = t13;
  t14 = l0;
  t15 = necrosis_bootstrap_rite_205(UINT64_C(7), t14);
  l5 = t15;
  t16 = l2;
  t17 = l3;
  t18 = l4;
  t19 = l5;
  t20 = necrosis_bootstrap_rite_136(UINT64_C(0), UINT64_C(4), t16, t17, t18, t19);
  t21 = t20 == UINT64_C(0);
  if (t21) goto b3; else goto b4;
b3: ;
  t22 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t23 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t22, (uintptr_t)t23);
  t24 = l0;
  t25 = necrosis_bootstrap_hold(necrosis_rt_display_int(t24));
  necrosis_rt_vec_push_bits(t22, (uintptr_t)t25);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[30]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 29,
      "\072\040\151\156\166\141\154\151\144\040\151\156\164\162\151\156\163\151\143\040\163\151\147\156\141\164\165\162\145"};
    t26 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t22, (uintptr_t)t26);
  t27 = necrosis_bootstrap_hold(necrosis_rt_format_join(t22));
  necrosis_rt_release(t22);
  necrosis_rt_panic(t27);
b4: ;
  t28 = l2;
  t29 = t28 == UINT64_C(8);
  if (t29) goto b5; else goto b6;
b5: ;
  t30 = UINT64_C(0) - UINT64_C(1);
  t31 = l0;
  t32 = necrosis_bootstrap_rite_199(UINT64_C(3), t30, t31);
  necrosis_bootstrap_rite_66(t32, 1);
  goto b7;
b6: ;
  goto b7;
b7: ;
  t33 = l3;
  t34 = t33 == UINT64_C(8);
  if (t34) goto b8; else goto b9;
b8: ;
  t35 = necrosis_bootstrap_rite_135(UINT64_C(4));
  l6 = t35;
  t36 = l6;
  t37 = t36 == UINT64_C(1);
  if (t37) goto b10; else goto b11;
b9: ;
  goto b40;
b10: ;
  t38 = l5;
  t39 = necrosis_bootstrap_signed_value(t38) > necrosis_bootstrap_signed_value(UINT64_C(6));
  l7 = t39;
  goto b12;
b11: ;
  l7 = 0;
  goto b12;
b12: ;
  t40 = l7;
  if (t40) goto b13; else goto b14;
b13: ;
  t41 = l5;
  t42 = necrosis_bootstrap_rite_124(t41);
  t43 = t42 != UINT64_C(0);
  l8 = t43;
  goto b15;
b14: ;
  l8 = 0;
  goto b15;
b15: ;
  t44 = l8;
  if (t44) goto b16; else goto b17;
b16: ;
  t45 = l0;
  t46 = necrosis_bootstrap_rite_212(UINT64_C(5), t45);
  l9 = t46;
  t47 = l9;
  t48 = l0;
  necrosis_bootstrap_rite_67(t47, t48);
  t49 = l1;
  if (t49) goto b18; else goto b19;
b17: ;
  goto b24;
b18: ;
  t50 = l0;
  t51 = necrosis_bootstrap_rite_212(UINT64_C(7), t50);
  l10 = t51;
  t52 = UINT64_C(0) - UINT64_C(1);
  t53 = necrosis_bootstrap_rite_118(UINT64_C(6), t52);
  t54 = t53 != UINT64_C(0);
  if (t54) goto b20; else goto b21;
b19: ;
  goto b23;
b20: ;
  t55 = l9;
  t56 = l10;
  t57 = necrosis_bootstrap_rite_119();
  t58 = l0;
  necrosis_bootstrap_rite_78(t55, t56, t57, UINT64_C(0), t58);
  goto b22;
b21: ;
  t59 = l9;
  t60 = l10;
  t61 = l0;
  necrosis_bootstrap_rite_78(t59, t60, UINT64_C(0), UINT64_C(1), t61);
  goto b22;
b22: ;
  goto b23;
b23: ;
  goto b24;
b24: ;
  t62 = l1;
  if (t62) goto b25; else goto b26;
b25: ;
  t63 = l6;
  t64 = t63 == UINT64_C(2);
  l11 = t64;
  goto b27;
b26: ;
  l11 = 0;
  goto b27;
b27: ;
  t65 = l11;
  if (t65) goto b28; else goto b29;
b28: ;
  t66 = l2;
  t67 = necrosis_bootstrap_signed_value(t66) > necrosis_bootstrap_signed_value(UINT64_C(6));
  l12 = t67;
  goto b30;
b29: ;
  l12 = 0;
  goto b30;
b30: ;
  t68 = l12;
  if (t68) goto b31; else goto b32;
b31: ;
  t69 = l2;
  t70 = necrosis_bootstrap_rite_124(t69);
  t71 = t70 != UINT64_C(0);
  l13 = t71;
  goto b33;
b32: ;
  l13 = 0;
  goto b33;
b33: ;
  t72 = l13;
  if (t72) goto b34; else goto b35;
b34: ;
  t73 = l0;
  t74 = necrosis_bootstrap_rite_212(UINT64_C(5), t73);
  l14 = t74;
  t75 = UINT64_C(0) - UINT64_C(1);
  t76 = l0;
  t77 = necrosis_bootstrap_rite_199(UINT64_C(3), t75, t76);
  l15 = t77;
  t78 = UINT64_C(0) - UINT64_C(1);
  t79 = necrosis_bootstrap_rite_118(UINT64_C(6), t78);
  t80 = t79 != UINT64_C(0);
  if (t80) goto b36; else goto b37;
b35: ;
  goto b39;
b36: ;
  t81 = l14;
  t82 = l15;
  t83 = necrosis_bootstrap_rite_119();
  t84 = l0;
  necrosis_bootstrap_rite_80(t81, t82, t83, UINT64_C(0), t84);
  goto b38;
b37: ;
  t85 = l14;
  t86 = l15;
  t87 = l0;
  necrosis_bootstrap_rite_80(t85, t86, UINT64_C(0), UINT64_C(1), t87);
  goto b38;
b38: ;
  goto b39;
b39: ;
  goto b40;
b40: ;
  t88 = l2;
  return t88;
}
static uint64_t necrosis_bootstrap_rite_207(uint64_t l0, uint64_t l1) {
  uint64_t l2;
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t l6;
  uint64_t l7;
  uint64_t l8;
  uint64_t l9;
  uint64_t l10;
  uint64_t l11;
  uint64_t l12;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  void * t4;
  void * t5;
  uint64_t t6;
  void * t7;
  void * t8;
  void * t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  void * t22;
  void * t23;
  uint64_t t24;
  void * t25;
  void * t26;
  uint64_t t27;
  void * t28;
  void * t29;
  uint64_t t30;
  uint64_t t31;
  uint64_t t32;
  void * t33;
  void * t34;
  uint64_t t35;
  void * t36;
  void * t37;
  void * t38;
  uint64_t t39;
  uint64_t t40;
  uint64_t t41;
  uint64_t t42;
  uint64_t t43;
  uint64_t t44;
  uint64_t t45;
  uint64_t t46;
  uint64_t t47;
  uint64_t t48;
  uint64_t t49;
  void * t50;
  void * t51;
  uint64_t t52;
  void * t53;
  void * t54;
  void * t55;
  uint64_t t56;
  uint64_t t57;
  uint64_t t58;
  uint64_t t59;
  uint64_t t60;
  uint64_t t61;
  uint64_t t62;
  uint64_t t63;
  uint64_t t64;
  uint64_t t65;
  void * t66;
  void * t67;
  uint64_t t68;
  void * t69;
  void * t70;
  void * t71;
  uint64_t t72;
  uint64_t t73;
  uint64_t t74;
  uint64_t t75;
  uint64_t t76;
  uint64_t t77;
  uint64_t t78;
  uint64_t t79;
  uint64_t t80;
  uint64_t t81;
  uint64_t t82;
  uint64_t t83;
  uint64_t t84;
  uint64_t t85;
  uint64_t t86;
  uint64_t t87;
  uint64_t t88;
  uint64_t t89;
  uint64_t t90;
  void * t91;
  void * t92;
  uint64_t t93;
  void * t94;
  void * t95;
  void * t96;
  uint64_t t97;
  uint64_t t98;
  uint64_t t99;
  uint64_t t100;
  uint64_t t101;
  uint64_t t102;
  uint64_t t103;
  uint64_t t104;
  uint64_t t105;
  uint64_t t106;
  uint64_t t107;
  uint64_t t108;
  uint64_t t109;
  uint64_t t110;
  uint64_t t111;
  uint64_t t112;
  uint64_t t113;
  uint64_t t114;
  uint64_t t115;
  uint64_t t116;
  uint64_t t117;
  uint64_t t118;
  uint64_t t119;
  uint64_t t120;
  uint64_t t121;
  t0 = necrosis_bootstrap_rite_137(UINT64_C(4));
  l2 = t0;
  t1 = l2;
  t2 = UINT64_C(0) - UINT64_C(2);
  t3 = t1 == t2;
  if (t3) goto b1; else goto b2;
b1: ;
  t4 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t5 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t4, (uintptr_t)t5);
  t6 = l0;
  t7 = necrosis_bootstrap_hold(necrosis_rt_display_int(t6));
  necrosis_rt_vec_push_bits(t4, (uintptr_t)t7);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[22]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 21,
      "\072\040\151\156\166\141\154\151\144\040\162\151\164\145\040\163\171\155\142\157\154"};
    t8 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t4, (uintptr_t)t8);
  t9 = necrosis_bootstrap_hold(necrosis_rt_format_join(t4));
  necrosis_rt_release(t4);
  necrosis_rt_panic(t9);
b2: ;
  t10 = necrosis_bootstrap_rite_115();
  t11 = t10 - UINT64_C(5);
  l3 = t11;
  t12 = l2;
  t13 = UINT64_C(0) - UINT64_C(1);
  t14 = t12 == t13;
  if (t14) goto b3; else goto b4;
b3: ;
  t15 = l0;
  t16 = l1;
  t17 = necrosis_bootstrap_rite_206(t15, t16);
  return t17;
b4: ;
  t18 = l2;
  t19 = necrosis_bootstrap_rite_138(t18);
  l4 = t19;
  t20 = l4;
  t21 = necrosis_bootstrap_signed_value(t20) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t21) goto b5; else goto b6;
b5: ;
  t22 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t23 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t22, (uintptr_t)t23);
  t24 = l0;
  t25 = necrosis_bootstrap_hold(necrosis_rt_display_int(t24));
  necrosis_rt_vec_push_bits(t22, (uintptr_t)t25);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[29]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 28,
      "\072\040\143\141\154\154\040\164\141\162\147\145\164\163\040\165\156\153\156\157\167\156\040\162\151\164\145\040"};
    t26 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t22, (uintptr_t)t26);
  t27 = l2;
  t28 = necrosis_bootstrap_hold(necrosis_rt_display_int(t27));
  necrosis_rt_vec_push_bits(t22, (uintptr_t)t28);
  t29 = necrosis_bootstrap_hold(necrosis_rt_format_join(t22));
  necrosis_rt_release(t22);
  necrosis_rt_panic(t29);
b6: ;
  t30 = l4;
  t31 = l3;
  t32 = t30 != t31;
  if (t32) goto b7; else goto b8;
b7: ;
  t33 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t34 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t33, (uintptr_t)t34);
  t35 = l0;
  t36 = necrosis_bootstrap_hold(necrosis_rt_display_int(t35));
  necrosis_rt_vec_push_bits(t33, (uintptr_t)t36);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[28]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 27,
      "\072\040\167\162\157\156\147\040\162\151\164\145\040\141\162\147\165\155\145\156\164\040\143\157\165\156\164"};
    t37 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t33, (uintptr_t)t37);
  t38 = necrosis_bootstrap_hold(necrosis_rt_format_join(t33));
  necrosis_rt_release(t33);
  necrosis_rt_panic(t38);
b8: ;
  t39 = l3;
  l5 = UINT64_C(0);
  goto b9;
b9: ;
  t40 = l5;
  t41 = necrosis_bootstrap_signed_value(t40) < necrosis_bootstrap_signed_value(t39);
  if (t41) goto b10; else goto b11;
b10: ;
  t42 = l5;
  t43 = t42 + UINT64_C(5);
  t44 = l0;
  t45 = necrosis_bootstrap_rite_191(t43, t44);
  t46 = l5;
  t47 = t46 + UINT64_C(1);
  t48 = necrosis_bootstrap_rite_139(t47);
  t49 = t45 != t48;
  if (t49) goto b12; else goto b13;
b11: ;
  t58 = l3;
  t59 = l0;
  necrosis_bootstrap_rite_203(t58, t59);
  t60 = necrosis_bootstrap_rite_139(UINT64_C(0));
  l6 = t60;
  t61 = necrosis_bootstrap_rite_116(UINT64_C(3));
  t62 = t61 == UINT64_C(30);
  t63 = l6;
  t64 = t63 == UINT64_C(1);
  t65 = t62 != t64;
  if (t65) goto b14; else goto b15;
b12: ;
  t50 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t51 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t50, (uintptr_t)t51);
  t52 = l0;
  t53 = necrosis_bootstrap_hold(necrosis_rt_display_int(t52));
  necrosis_rt_vec_push_bits(t50, (uintptr_t)t53);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[32]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 31,
      "\072\040\162\151\164\145\040\141\162\147\165\155\145\156\164\040\164\151\163\163\165\145\040\155\151\163\155\141\164\143\150"};
    t54 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t50, (uintptr_t)t54);
  t55 = necrosis_bootstrap_hold(necrosis_rt_format_join(t50));
  necrosis_rt_release(t50);
  necrosis_rt_panic(t55);
b13: ;
  t56 = l5;
  t57 = t56 + UINT64_C(1);
  l5 = t57;
  goto b9;
b14: ;
  t66 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t67 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t66, (uintptr_t)t67);
  t68 = l0;
  t69 = necrosis_bootstrap_hold(necrosis_rt_display_int(t68));
  necrosis_rt_vec_push_bits(t66, (uintptr_t)t69);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[44]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 43,
      "\072\040\143\141\154\154\040\162\145\163\165\154\164\040\144\157\145\163\040\156\157\164\040\155\141\164\143\150\040\162\151\164"
      "\145\040\163\151\147\156\141\164\165\162\145"};
    t70 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t66, (uintptr_t)t70);
  t71 = necrosis_bootstrap_hold(necrosis_rt_format_join(t66));
  necrosis_rt_release(t66);
  necrosis_rt_panic(t71);
b15: ;
  t72 = l6;
  t73 = t72 == UINT64_C(8);
  if (t73) goto b16; else goto b17;
b16: ;
  t74 = UINT64_C(0) - UINT64_C(1);
  t75 = l0;
  t76 = necrosis_bootstrap_rite_199(UINT64_C(3), t74, t75);
  necrosis_bootstrap_rite_66(t76, 0);
  goto b18;
b17: ;
  goto b18;
b18: ;
  t77 = l1;
  if (t77) goto b19; else goto b20;
b19: ;
  t78 = l6;
  t79 = t78 == UINT64_C(8);
  if (t79) goto b23; else goto b22;
b20: ;
  l7 = 0;
  goto b21;
b21: ;
  t87 = l7;
  if (t87) goto b28; else goto b29;
b22: ;
  t80 = l6;
  t81 = necrosis_bootstrap_signed_value(t80) > necrosis_bootstrap_signed_value(UINT64_C(6));
  if (t81) goto b25; else goto b26;
b23: ;
  l8 = 1;
  goto b24;
b24: ;
  t86 = l8;
  l7 = t86;
  goto b21;
b25: ;
  t82 = l6;
  t83 = necrosis_bootstrap_rite_124(t82);
  t84 = t83 != UINT64_C(0);
  l9 = t84;
  goto b27;
b26: ;
  l9 = 0;
  goto b27;
b27: ;
  t85 = l9;
  l8 = t85;
  goto b24;
b28: ;
  t88 = l2;
  t89 = necrosis_bootstrap_rite_93(t88);
  t90 = t89 == UINT64_C(0);
  if (t90) goto b30; else goto b31;
b29: ;
  goto b38;
b30: ;
  t91 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t92 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t91, (uintptr_t)t92);
  t93 = l0;
  t94 = necrosis_bootstrap_hold(necrosis_rt_display_int(t93));
  necrosis_rt_vec_push_bits(t91, (uintptr_t)t94);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[39]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 38,
      "\072\040\143\157\165\154\144\040\156\157\164\040\164\162\141\143\153\040\142\157\162\162\157\167\145\144\040\143\141\154\154\040"
      "\162\145\163\165\154\164"};
    t95 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t91, (uintptr_t)t95);
  t96 = necrosis_bootstrap_hold(necrosis_rt_format_join(t91));
  necrosis_rt_release(t91);
  necrosis_rt_panic(t96);
b31: ;
  t97 = UINT64_C(0) - UINT64_C(1);
  t98 = l0;
  t99 = necrosis_bootstrap_rite_199(UINT64_C(3), t97, t98);
  l10 = t99;
  t100 = l3;
  l11 = UINT64_C(0);
  goto b32;
b32: ;
  t101 = l11;
  t102 = necrosis_bootstrap_signed_value(t101) < necrosis_bootstrap_signed_value(t100);
  if (t102) goto b33; else goto b34;
b33: ;
  t103 = l11;
  t104 = necrosis_bootstrap_rite_94(t103);
  t105 = t104 != UINT64_C(0);
  if (t105) goto b35; else goto b36;
b34: ;
  goto b38;
b35: ;
  t106 = l11;
  t107 = t106 + UINT64_C(5);
  t108 = l0;
  t109 = necrosis_bootstrap_rite_212(t107, t108);
  l12 = t109;
  t110 = l10;
  t111 = l12;
  t112 = l6;
  t113 = t112 == UINT64_C(8);
  t114 = l11;
  t115 = t114 + UINT64_C(1);
  t116 = necrosis_bootstrap_rite_139(t115);
  t117 = t116 == UINT64_C(8);
  t118 = l0;
  necrosis_bootstrap_rite_81(t110, t111, t113, t117, t118);
  goto b37;
b36: ;
  goto b37;
b37: ;
  t119 = l11;
  t120 = t119 + UINT64_C(1);
  l11 = t120;
  goto b32;
b38: ;
  t121 = l6;
  return t121;
}
static uint64_t necrosis_bootstrap_rite_208(uint64_t l0, uint64_t l1) {
  uint64_t l2;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  t0 = l0;
  t1 = l1;
  t2 = necrosis_bootstrap_rite_190(UINT64_C(0), t0, t1);
  l2 = t2;
  t3 = l0;
  t4 = l1;
  necrosis_bootstrap_rite_29(t3, t4);
  t5 = l2;
  return t5;
}
static uint64_t necrosis_bootstrap_rite_209(uint64_t l0, uint64_t l1) {
  uint64_t l2;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  void * t4;
  void * t5;
  uint64_t t6;
  void * t7;
  void * t8;
  void * t9;
  uint64_t t10;
  t0 = l0;
  t1 = necrosis_bootstrap_rite_126(t0);
  l2 = t1;
  t2 = l2;
  t3 = t2 == UINT64_C(0);
  if (t3) goto b1; else goto b2;
b1: ;
  t4 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t5 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t4, (uintptr_t)t5);
  t6 = l1;
  t7 = necrosis_bootstrap_hold(necrosis_rt_display_int(t6));
  necrosis_rt_vec_push_bits(t4, (uintptr_t)t7);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[35]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 34,
      "\072\040\157\160\145\162\141\164\151\157\156\040\162\145\161\165\151\162\145\163\040\141\156\040\157\167\156\145\144\040\163\154"
      "\157\164"};
    t8 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t4, (uintptr_t)t8);
  t9 = necrosis_bootstrap_hold(necrosis_rt_format_join(t4));
  necrosis_rt_release(t4);
  necrosis_rt_panic(t9);
b2: ;
  t10 = l2;
  return t10;
}
static uint64_t necrosis_bootstrap_rite_210(uint64_t l0, uint64_t l1, uint64_t l2) {
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t l6;
  uint64_t l7;
  uint64_t l8;
  uint64_t l9;
  uint64_t l10;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  void * t6;
  void * t7;
  uint64_t t8;
  void * t9;
  void * t10;
  void * t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t t24;
  uint64_t t25;
  uint64_t t26;
  uint64_t t27;
  uint64_t t28;
  uint64_t t29;
  uint64_t t30;
  uint64_t t31;
  uint64_t t32;
  uint64_t t33;
  uint64_t t34;
  uint64_t t35;
  uint64_t t36;
  uint64_t t37;
  uint64_t t38;
  uint64_t t39;
  uint64_t t40;
  uint64_t t41;
  uint64_t t42;
  uint64_t t43;
  uint64_t t44;
  uint64_t t45;
  uint64_t t46;
  uint64_t t47;
  uint64_t t48;
  uint64_t t49;
  uint64_t t50;
  uint64_t t51;
  uint64_t t52;
  uint64_t t53;
  t0 = l0;
  t1 = necrosis_bootstrap_rite_129(t0);
  t2 = t1 != UINT64_C(0);
  if (t2) goto b1; else goto b2;
b1: ;
  t3 = necrosis_bootstrap_rite_119();
  l3 = t3;
  t4 = l2;
  t5 = !t4;
  if (t5) goto b3; else goto b4;
b2: ;
  t22 = l0;
  t23 = necrosis_bootstrap_rite_128(t22);
  l5 = t23;
  t24 = l5;
  t25 = necrosis_bootstrap_signed_value(t24) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t25) goto b5; else goto b6;
b3: ;
  t6 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t7 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t6, (uintptr_t)t7);
  t8 = l1;
  t9 = necrosis_bootstrap_hold(necrosis_rt_display_int(t8));
  necrosis_rt_vec_push_bits(t6, (uintptr_t)t9);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[57]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 56,
      "\072\040\141\040\162\145\146\145\162\145\156\143\145\144\040\157\167\156\145\162\040\143\141\156\040\157\156\154\171\040\142\145"
      "\040\144\162\157\160\160\145\144\040\142\171\040\151\164\163\040\157\167\156\040\163\154\157\164"};
    t10 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t6, (uintptr_t)t10);
  t11 = necrosis_bootstrap_hold(necrosis_rt_format_join(t6));
  necrosis_rt_release(t6);
  necrosis_rt_panic(t11);
b4: ;
  t12 = l3;
  t13 = l1;
  t14 = necrosis_bootstrap_rite_190(UINT64_C(1), t12, t13);
  t15 = necrosis_rt_rem(t14, UINT64_C(32768));
  l4 = t15;
  t16 = l3;
  t17 = l1;
  necrosis_bootstrap_rite_26(t16, t17);
  t18 = l4;
  t19 = necrosis_bootstrap_rite_124(t18);
  t20 = l1;
  t21 = necrosis_bootstrap_rite_209(t19, t20);
  return t21;
b5: ;
  t26 = necrosis_bootstrap_rite_119();
  l6 = t26;
  t27 = l6;
  t28 = l1;
  t29 = necrosis_bootstrap_rite_190(UINT64_C(1), t27, t28);
  t30 = necrosis_rt_rem(t29, UINT64_C(32768));
  l7 = t30;
  t31 = l7;
  t32 = l1;
  t33 = necrosis_bootstrap_rite_209(t31, t32);
  l8 = t33;
  t34 = l2;
  if (t34) goto b7; else goto b8;
b6: ;
  t40 = l0;
  t41 = UINT64_C(0) - UINT64_C(1);
  t42 = l1;
  t43 = necrosis_bootstrap_rite_199(t40, t41, t42);
  l9 = t43;
  t44 = l9;
  t45 = l1;
  t46 = necrosis_bootstrap_rite_190(UINT64_C(0), t44, t45);
  t47 = l1;
  t48 = necrosis_bootstrap_rite_209(t46, t47);
  l10 = t48;
  t49 = l2;
  if (t49) goto b10; else goto b11;
b7: ;
  t35 = l6;
  t36 = l1;
  necrosis_bootstrap_rite_32(t35, t36);
  goto b9;
b8: ;
  t37 = l6;
  t38 = l1;
  necrosis_bootstrap_rite_34(t37, t38, 0);
  goto b9;
b9: ;
  t39 = l8;
  return t39;
b10: ;
  t50 = l9;
  t51 = l1;
  necrosis_bootstrap_rite_29(t50, t51);
  goto b12;
b11: ;
  t52 = l9;
  necrosis_bootstrap_rite_31(t52);
  goto b12;
b12: ;
  t53 = l10;
  return t53;
}
static uint64_t necrosis_bootstrap_rite_211(uint64_t l0, uint64_t l1) {
  uint64_t l2;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  void * t6;
  void * t7;
  uint64_t t8;
  void * t9;
  void * t10;
  void * t11;
  uint64_t t12;
  t0 = l0;
  t1 = l1;
  t2 = necrosis_bootstrap_rite_191(t0, t1);
  t3 = necrosis_bootstrap_rite_124(t2);
  l2 = t3;
  t4 = l2;
  t5 = t4 == UINT64_C(0);
  if (t5) goto b1; else goto b2;
b1: ;
  t6 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t7 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t6, (uintptr_t)t7);
  t8 = l1;
  t9 = necrosis_bootstrap_hold(necrosis_rt_display_int(t8));
  necrosis_rt_vec_push_bits(t6, (uintptr_t)t9);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[41]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 40,
      "\072\040\157\160\145\162\141\164\151\157\156\040\162\145\161\165\151\162\145\163\040\141\040\155\165\164\141\142\154\145\040\162"
      "\145\146\145\162\145\156\143\145"};
    t10 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t6, (uintptr_t)t10);
  t11 = necrosis_bootstrap_hold(necrosis_rt_format_join(t6));
  necrosis_rt_release(t6);
  necrosis_rt_panic(t11);
b2: ;
  t12 = l2;
  return t12;
}
static uint64_t necrosis_bootstrap_rite_212(uint64_t l0, uint64_t l1) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  void * t3;
  void * t4;
  uint64_t t5;
  void * t6;
  void * t7;
  void * t8;
  uint64_t t9;
  t0 = l0;
  t1 = necrosis_bootstrap_rite_128(t0);
  t2 = necrosis_bootstrap_signed_value(t1) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t2) goto b1; else goto b2;
b1: ;
  t3 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t4 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t3, (uintptr_t)t4);
  t5 = l1;
  t6 = necrosis_bootstrap_hold(necrosis_rt_display_int(t5));
  necrosis_rt_vec_push_bits(t3, (uintptr_t)t6);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[40]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 39,
      "\072\040\155\165\164\141\142\154\145\040\162\145\146\145\162\145\156\143\145\040\155\165\163\164\040\142\145\040\141\040\164\145"
      "\155\160\157\162\141\162\171"};
    t7 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t3, (uintptr_t)t7);
  t8 = necrosis_bootstrap_hold(necrosis_rt_format_join(t3));
  necrosis_rt_release(t3);
  necrosis_rt_panic(t8);
b2: ;
  t9 = necrosis_bootstrap_rite_119();
  return t9;
}
static void necrosis_bootstrap_rite_213(uint64_t l0, uint64_t * l1, uint64_t l2) {
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t l6;
  uint64_t l7;
  uint64_t l8;
  uint64_t l9;
  uint64_t l10;
  uint64_t l11;
  uint64_t l12;
  uint64_t l13;
  uint64_t l14;
  uint64_t l15;
  uint64_t l16;
  uint64_t l17;
  uint64_t l18;
  uint64_t l19;
  uint64_t l20;
  uint64_t l21;
  uint64_t l22;
  uint64_t l23;
  uint64_t l24;
  uint64_t l25;
  uint64_t l26;
  uint64_t l27;
  uint64_t l28;
  uint64_t l29;
  uint64_t l30;
  uint64_t l31;
  uint64_t l32;
  uint64_t l33;
  uint64_t l34;
  uint64_t l35;
  uint64_t l36;
  uint64_t l37;
  uint64_t l38;
  uint64_t l39;
  uint64_t l40;
  uint64_t l41;
  uint64_t l42;
  uint64_t l43;
  uint64_t l44;
  uint64_t l45;
  uint64_t l46;
  uint64_t l47;
  uint64_t l48;
  uint64_t l49;
  uint64_t l50;
  uint64_t l51;
  uint64_t l52;
  uint64_t l53;
  uint64_t l54;
  uint64_t l55;
  uint64_t l56;
  uint64_t l57;
  uint64_t l58;
  uint64_t l59;
  uint64_t l60;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  void * t3;
  void * t4;
  uint64_t t5;
  void * t6;
  void * t7;
  void * t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t t24;
  uint64_t t25;
  uint64_t t26;
  uint64_t t27;
  uint64_t t28;
  uint64_t t29;
  uint64_t t30;
  void * t31;
  void * t32;
  uint64_t t33;
  void * t34;
  void * t35;
  void * t36;
  uint64_t t37;
  uint64_t t38;
  uint64_t t39;
  uint64_t t40;
  uint64_t t41;
  uint64_t t42;
  uint64_t t43;
  uint64_t t44;
  uint64_t t45;
  uint64_t t46;
  uint64_t t47;
  uint64_t t48;
  uint64_t t49;
  uint64_t t50;
  uint64_t t51;
  uint64_t t52;
  uint64_t t53;
  uint64_t t54;
  uint64_t t55;
  uint64_t t56;
  uint64_t t57;
  uint64_t t58;
  uint64_t t59;
  uint64_t t60;
  uint64_t t61;
  uint64_t t62;
  uint64_t t63;
  uint64_t t64;
  uint64_t t65;
  uint64_t t66;
  uint64_t t67;
  uint64_t t68;
  uint64_t t69;
  uint64_t t70;
  uint64_t t71;
  uint64_t t72;
  uint64_t t73;
  uint64_t t74;
  uint64_t t75;
  uint64_t t76;
  uint64_t t77;
  uint64_t t78;
  uint64_t t79;
  uint64_t t80;
  uint64_t t81;
  uint64_t t82;
  uint64_t t83;
  uint64_t t84;
  uint64_t t85;
  uint64_t t86;
  uint64_t t87;
  uint64_t t88;
  uint64_t t89;
  uint64_t t90;
  uint64_t t91;
  uint64_t t92;
  uint64_t t93;
  uint64_t t94;
  uint64_t t95;
  uint64_t t96;
  uint64_t t97;
  uint64_t t98;
  uint64_t t99;
  uint64_t t100;
  uint64_t t101;
  uint64_t t102;
  uint64_t t103;
  uint64_t t104;
  uint64_t t105;
  uint64_t t106;
  uint64_t t107;
  uint64_t t108;
  uint64_t t109;
  void * t110;
  void * t111;
  uint64_t t112;
  void * t113;
  void * t114;
  void * t115;
  uint64_t t116;
  uint64_t t117;
  uint64_t * t118;
  uint64_t t119;
  uint64_t t120;
  uint64_t t121;
  uint64_t t122;
  uint64_t t123;
  uint64_t t124;
  uint64_t t125;
  uint64_t t126;
  uint64_t t127;
  uint64_t t128;
  uint64_t t129;
  uint64_t t130;
  uint64_t t131;
  uint64_t t132;
  uint64_t t133;
  uint64_t t134;
  uint64_t t135;
  uint64_t t136;
  uint64_t t137;
  uint64_t t138;
  uint64_t t139;
  uint64_t t140;
  void * t141;
  void * t142;
  uint64_t t143;
  void * t144;
  void * t145;
  void * t146;
  uint64_t t147;
  uint64_t * t148;
  uint64_t t149;
  uint64_t t150;
  uint64_t t151;
  uint64_t t152;
  uint64_t t153;
  uint64_t t154;
  uint64_t t155;
  uint64_t t156;
  uint64_t t157;
  uint64_t t158;
  uint64_t t159;
  uint64_t t160;
  uint64_t t161;
  uint64_t t162;
  uint64_t t163;
  uint64_t t164;
  uint64_t t165;
  uint64_t t166;
  uint64_t t167;
  uint64_t t168;
  uint64_t t169;
  uint64_t t170;
  void * t171;
  void * t172;
  uint64_t t173;
  void * t174;
  void * t175;
  void * t176;
  uint64_t t177;
  uint64_t t178;
  uint64_t * t179;
  uint64_t t180;
  uint64_t t181;
  uint64_t t182;
  uint64_t t183;
  uint64_t t184;
  uint64_t t185;
  uint64_t t186;
  uint64_t t187;
  uint64_t t188;
  uint64_t t189;
  uint64_t t190;
  uint64_t t191;
  uint64_t t192;
  uint64_t t193;
  uint64_t t194;
  uint64_t t195;
  uint64_t t196;
  uint64_t t197;
  uint64_t * t198;
  uint64_t t199;
  uint64_t t200;
  uint64_t t201;
  uint64_t t202;
  uint64_t t203;
  uint64_t t204;
  uint64_t t205;
  uint64_t t206;
  uint64_t t207;
  uint64_t t208;
  uint64_t t209;
  uint64_t t210;
  uint64_t t211;
  void * t212;
  void * t213;
  uint64_t t214;
  void * t215;
  void * t216;
  void * t217;
  uint64_t t218;
  uint64_t t219;
  uint64_t * t220;
  uint64_t t221;
  uint64_t t222;
  uint64_t t223;
  uint64_t t224;
  uint64_t t225;
  uint64_t t226;
  uint64_t t227;
  uint64_t t228;
  uint64_t t229;
  uint64_t t230;
  uint64_t t231;
  uint64_t t232;
  uint64_t t233;
  uint64_t t234;
  uint64_t t235;
  uint64_t t236;
  uint64_t t237;
  void * t238;
  void * t239;
  uint64_t t240;
  void * t241;
  void * t242;
  void * t243;
  uint64_t t244;
  uint64_t t245;
  uint64_t * t246;
  uint64_t t247;
  uint64_t t248;
  uint64_t t249;
  uint64_t t250;
  uint64_t t251;
  uint64_t t252;
  uint64_t t253;
  uint64_t t254;
  uint64_t t255;
  uint64_t t256;
  uint64_t t257;
  uint64_t t258;
  uint64_t t259;
  uint64_t t260;
  uint64_t t261;
  uint64_t t262;
  uint64_t t263;
  uint64_t * t264;
  uint64_t t265;
  uint64_t t266;
  uint64_t t267;
  uint64_t t268;
  uint64_t t269;
  uint64_t t270;
  uint64_t t271;
  uint64_t t272;
  uint64_t * t273;
  uint64_t t274;
  uint64_t t275;
  uint64_t t276;
  uint64_t t277;
  uint64_t t278;
  uint64_t t279;
  uint64_t t280;
  uint64_t t281;
  uint64_t t282;
  uint64_t t283;
  uint64_t t284;
  uint64_t t285;
  uint64_t * t286;
  uint64_t t287;
  uint64_t t288;
  uint64_t t289;
  uint64_t t290;
  uint64_t t291;
  uint64_t t292;
  uint64_t t293;
  uint64_t t294;
  uint64_t t295;
  uint64_t t296;
  uint64_t t297;
  uint64_t t298;
  uint64_t t299;
  uint64_t t300;
  uint64_t t301;
  uint64_t t302;
  uint64_t t303;
  uint64_t t304;
  uint64_t t305;
  uint64_t t306;
  uint64_t t307;
  uint64_t t308;
  uint64_t t309;
  uint64_t t310;
  uint64_t t311;
  uint64_t t312;
  uint64_t t313;
  uint64_t t314;
  uint64_t t315;
  uint64_t t316;
  uint64_t t317;
  uint64_t t318;
  uint64_t t319;
  uint64_t t320;
  uint64_t t321;
  uint64_t t322;
  uint64_t t323;
  uint64_t t324;
  void * t325;
  void * t326;
  uint64_t t327;
  void * t328;
  void * t329;
  void * t330;
  uint64_t t331;
  uint64_t t332;
  uint64_t t333;
  uint64_t t334;
  uint64_t * t335;
  uint64_t t336;
  uint64_t t337;
  uint64_t t338;
  uint64_t t339;
  uint64_t t340;
  uint64_t t341;
  uint64_t t342;
  uint64_t t343;
  void * t344;
  void * t345;
  uint64_t t346;
  void * t347;
  void * t348;
  void * t349;
  void * t350;
  void * t351;
  uint64_t t352;
  void * t353;
  void * t354;
  void * t355;
  t0 = necrosis_bootstrap_rite_115();
  l3 = t0;
  t1 = l3;
  t2 = necrosis_bootstrap_signed_value(t1) < necrosis_bootstrap_signed_value(UINT64_C(3));
  if (t2) goto b1; else goto b2;
b1: ;
  t3 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t4 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t3, (uintptr_t)t4);
  t5 = l0;
  t6 = necrosis_bootstrap_hold(necrosis_rt_display_int(t5));
  necrosis_rt_vec_push_bits(t3, (uintptr_t)t6);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[22]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 21,
      "\072\040\155\151\163\163\151\156\147\040\151\156\163\164\162\165\143\164\151\157\156"};
    t7 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t3, (uintptr_t)t7);
  t8 = necrosis_bootstrap_hold(necrosis_rt_format_join(t3));
  necrosis_rt_release(t3);
  necrosis_rt_panic(t8);
b2: ;
  t9 = l0;
  necrosis_bootstrap_rite_200(UINT64_C(1), t9);
  t10 = necrosis_bootstrap_rite_116(UINT64_C(2));
  l4 = t10;
  t11 = l4;
  t12 = t11 == UINT64_C(15);
  if (t12) goto b3; else goto b4;
b3: ;
  t13 = l3;
  t14 = t13 == UINT64_C(4);
  l5 = t14;
  goto b5;
b4: ;
  l5 = 0;
  goto b5;
b5: ;
  t15 = l5;
  if (t15) goto b6; else goto b7;
b6: ;
  t16 = l0;
  t17 = necrosis_bootstrap_rite_210(UINT64_C(3), t16, 0);
  l6 = t17;
  return;
b7: ;
  t18 = l4;
  t19 = t18 == UINT64_C(35);
  if (t19) goto b8; else goto b9;
b8: ;
  t20 = l3;
  t21 = t20 == UINT64_C(4);
  l7 = t21;
  goto b10;
b9: ;
  l7 = 0;
  goto b10;
b10: ;
  t22 = l7;
  if (t22) goto b11; else goto b12;
b11: ;
  t23 = UINT64_C(0) - UINT64_C(1);
  t24 = l0;
  t25 = necrosis_bootstrap_rite_199(UINT64_C(3), t23, t24);
  l8 = t25;
  t26 = l8;
  t27 = l0;
  t28 = necrosis_bootstrap_rite_190(UINT64_C(0), t26, t27);
  t29 = necrosis_bootstrap_rite_127(t28);
  t30 = t29 == UINT64_C(0);
  if (t30) goto b13; else goto b14;
b12: ;
  t38 = l4;
  t39 = t38 == UINT64_C(23);
  if (t39) goto b15; else goto b16;
b13: ;
  t31 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t32 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t31, (uintptr_t)t32);
  t33 = l0;
  t34 = necrosis_bootstrap_hold(necrosis_rt_display_int(t33));
  necrosis_rt_vec_push_bits(t31, (uintptr_t)t34);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[35]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 34,
      "\072\040\162\145\154\145\141\163\145\040\162\145\161\165\151\162\145\163\040\141\040\143\157\165\156\164\145\144\040\154\157\143"
      "\141\154"};
    t35 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t31, (uintptr_t)t35);
  t36 = necrosis_bootstrap_hold(necrosis_rt_format_join(t31));
  necrosis_rt_release(t31);
  necrosis_rt_panic(t36);
b14: ;
  t37 = l8;
  necrosis_bootstrap_rite_31(t37);
  return;
b15: ;
  t40 = l3;
  t41 = t40 == UINT64_C(5);
  l9 = t41;
  goto b17;
b16: ;
  l9 = 0;
  goto b17;
b17: ;
  t42 = l9;
  if (t42) goto b18; else goto b19;
b18: ;
  t43 = UINT64_C(0) - UINT64_C(1);
  t44 = l0;
  t45 = necrosis_bootstrap_rite_199(UINT64_C(3), t43, t44);
  l10 = t45;
  t46 = l0;
  t47 = necrosis_bootstrap_rite_191(UINT64_C(4), t46);
  l11 = t47;
  t48 = l11;
  t49 = l10;
  t50 = l0;
  t51 = necrosis_bootstrap_rite_190(UINT64_C(0), t49, t50);
  t52 = l0;
  necrosis_bootstrap_rite_192(t48, t51, t52);
  t53 = l11;
  t54 = necrosis_bootstrap_signed_value(t53) > necrosis_bootstrap_signed_value(UINT64_C(6));
  if (t54) goto b20; else goto b21;
b19: ;
  t75 = l4;
  t76 = t75 == UINT64_C(29);
  if (t76) goto b38; else goto b39;
b20: ;
  t55 = l11;
  t56 = necrosis_bootstrap_rite_126(t55);
  t57 = t56 != UINT64_C(0);
  l12 = t57;
  goto b22;
b21: ;
  l12 = 0;
  goto b22;
b22: ;
  t58 = l12;
  if (t58) goto b23; else goto b24;
b23: ;
  t59 = l0;
  necrosis_bootstrap_rite_202(UINT64_C(4), t59, 0);
  goto b25;
b24: ;
  goto b25;
b25: ;
  t60 = l11;
  t61 = t60 == UINT64_C(8);
  if (t61) goto b27; else goto b26;
b26: ;
  t62 = l2;
  if (t62) goto b29; else goto b30;
b27: ;
  l13 = 1;
  goto b28;
b28: ;
  t70 = l13;
  if (t70) goto b35; else goto b36;
b29: ;
  t63 = l11;
  t64 = necrosis_bootstrap_signed_value(t63) > necrosis_bootstrap_signed_value(UINT64_C(6));
  l14 = t64;
  goto b31;
b30: ;
  l14 = 0;
  goto b31;
b31: ;
  t65 = l14;
  if (t65) goto b32; else goto b33;
b32: ;
  t66 = l11;
  t67 = necrosis_bootstrap_rite_124(t66);
  t68 = t67 != UINT64_C(0);
  l15 = t68;
  goto b34;
b33: ;
  l15 = 0;
  goto b34;
b34: ;
  t69 = l15;
  l13 = t69;
  goto b28;
b35: ;
  t71 = l10;
  t72 = l0;
  t73 = necrosis_bootstrap_rite_212(UINT64_C(4), t72);
  necrosis_bootstrap_rite_55(t71, t73, 1);
  goto b37;
b36: ;
  goto b37;
b37: ;
  t74 = l10;
  necrosis_bootstrap_rite_30(t74);
  return;
b38: ;
  t77 = l3;
  t78 = t77 == UINT64_C(5);
  l16 = t78;
  goto b40;
b39: ;
  l16 = 0;
  goto b40;
b40: ;
  t79 = l16;
  if (t79) goto b41; else goto b42;
b41: ;
  t80 = l0;
  t81 = necrosis_bootstrap_rite_191(UINT64_C(4), t80);
  l17 = t81;
  t82 = l17;
  t83 = l0;
  t84 = necrosis_bootstrap_rite_211(UINT64_C(3), t83);
  t85 = l0;
  necrosis_bootstrap_rite_192(t82, t84, t85);
  t86 = l17;
  t87 = necrosis_bootstrap_signed_value(t86) > necrosis_bootstrap_signed_value(UINT64_C(6));
  if (t87) goto b43; else goto b44;
b42: ;
  t93 = l4;
  t94 = t93 == UINT64_C(22);
  if (t94) goto b49; else goto b50;
b43: ;
  t88 = l17;
  t89 = necrosis_bootstrap_rite_126(t88);
  t90 = t89 != UINT64_C(0);
  l18 = t90;
  goto b45;
b44: ;
  l18 = 0;
  goto b45;
b45: ;
  t91 = l18;
  if (t91) goto b46; else goto b47;
b46: ;
  t92 = l0;
  necrosis_bootstrap_rite_202(UINT64_C(4), t92, 0);
  goto b48;
b47: ;
  goto b48;
b48: ;
  return;
b49: ;
  t95 = l3;
  t96 = t95 == UINT64_C(5);
  l19 = t96;
  goto b51;
b50: ;
  l19 = 0;
  goto b51;
b51: ;
  t97 = l19;
  if (t97) goto b52; else goto b53;
b52: ;
  t98 = UINT64_C(0) - UINT64_C(1);
  t99 = l0;
  t100 = necrosis_bootstrap_rite_199(UINT64_C(4), t98, t99);
  l20 = t100;
  t101 = l20;
  t102 = l0;
  t103 = necrosis_bootstrap_rite_208(t101, t102);
  l21 = t103;
  t104 = l21;
  t105 = necrosis_bootstrap_signed_value(t104) > necrosis_bootstrap_signed_value(UINT64_C(6));
  if (t105) goto b54; else goto b55;
b53: ;
  t134 = l4;
  t135 = t134 == UINT64_C(24);
  if (t135) goto b71; else goto b72;
b54: ;
  t106 = l21;
  t107 = necrosis_bootstrap_rite_126(t106);
  t108 = t107 != UINT64_C(0);
  l22 = t108;
  goto b56;
b55: ;
  l22 = 0;
  goto b56;
b56: ;
  t109 = l22;
  if (t109) goto b57; else goto b58;
b57: ;
  t110 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t111 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t110, (uintptr_t)t111);
  t112 = l0;
  t113 = necrosis_bootstrap_hold(necrosis_rt_display_int(t112));
  necrosis_rt_vec_push_bits(t110, (uintptr_t)t113);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[48]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 47,
      "\072\040\157\167\156\145\144\040\154\157\143\141\154\163\040\162\145\161\165\151\162\145\040\164\141\153\145\137\157\167\156\145"
      "\144\040\157\162\040\162\145\141\144\137\157\167\156\145\144"};
    t114 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t110, (uintptr_t)t114);
  t115 = necrosis_bootstrap_hold(necrosis_rt_format_join(t110));
  necrosis_rt_release(t110);
  necrosis_rt_panic(t115);
b58: ;
  t116 = l21;
  t117 = l0;
  t118 = l1;
  necrosis_bootstrap_rite_193(t116, t117, t118);
  t119 = l21;
  t120 = t119 == UINT64_C(8);
  if (t120) goto b60; else goto b59;
b59: ;
  t121 = l2;
  if (t121) goto b62; else goto b63;
b60: ;
  l23 = 1;
  goto b61;
b61: ;
  t129 = l23;
  if (t129) goto b68; else goto b69;
b62: ;
  t122 = l21;
  t123 = necrosis_bootstrap_signed_value(t122) > necrosis_bootstrap_signed_value(UINT64_C(6));
  l24 = t123;
  goto b64;
b63: ;
  l24 = 0;
  goto b64;
b64: ;
  t124 = l24;
  if (t124) goto b65; else goto b66;
b65: ;
  t125 = l21;
  t126 = necrosis_bootstrap_rite_124(t125);
  t127 = t126 != UINT64_C(0);
  l25 = t127;
  goto b67;
b66: ;
  l25 = 0;
  goto b67;
b67: ;
  t128 = l25;
  l23 = t128;
  goto b61;
b68: ;
  t130 = l20;
  t131 = UINT64_C(0) - UINT64_C(1);
  t132 = l0;
  t133 = necrosis_bootstrap_rite_199(UINT64_C(3), t131, t132);
  necrosis_bootstrap_rite_55(t130, t133, 0);
  goto b70;
b69: ;
  goto b70;
b70: ;
  return;
b71: ;
  t136 = l3;
  t137 = t136 == UINT64_C(5);
  l26 = t137;
  goto b73;
b72: ;
  l26 = 0;
  goto b73;
b73: ;
  t138 = l26;
  if (t138) goto b74; else goto b75;
b74: ;
  t139 = necrosis_bootstrap_rite_97();
  t140 = t139 == UINT64_C(0);
  if (t140) goto b76; else goto b77;
b75: ;
  t149 = l4;
  t150 = t149 == UINT64_C(25);
  if (t150) goto b79; else goto b78;
b76: ;
  t141 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t142 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t141, (uintptr_t)t142);
  t143 = l0;
  t144 = necrosis_bootstrap_hold(necrosis_rt_display_int(t143));
  necrosis_rt_vec_push_bits(t141, (uintptr_t)t144);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[40]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 39,
      "\072\040\151\156\166\141\154\151\144\040\125\124\106\055\070\040\163\164\162\151\156\147\040\154\151\164\145\162\141\154\040\145"
      "\156\143\157\144\151\156\147"};
    t145 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t141, (uintptr_t)t145);
  t146 = necrosis_bootstrap_hold(necrosis_rt_format_join(t141));
  necrosis_rt_release(t141);
  necrosis_rt_panic(t146);
b77: ;
  t147 = l0;
  t148 = l1;
  necrosis_bootstrap_rite_193(UINT64_C(6), t147, t148);
  return;
b78: ;
  t151 = l4;
  t152 = t151 == UINT64_C(26);
  l27 = t152;
  goto b80;
b79: ;
  l27 = 1;
  goto b80;
b80: ;
  t153 = l27;
  if (t153) goto b81; else goto b82;
b81: ;
  t154 = l3;
  t155 = t154 == UINT64_C(5);
  l28 = t155;
  goto b83;
b82: ;
  l28 = 0;
  goto b83;
b83: ;
  t156 = l28;
  if (t156) goto b84; else goto b85;
b84: ;
  t157 = l0;
  t158 = necrosis_bootstrap_rite_191(UINT64_C(4), t157);
  l29 = t158;
  t159 = l4;
  t160 = t159 == UINT64_C(25);
  if (t160) goto b86; else goto b87;
b85: ;
  t180 = l4;
  t181 = t180 == UINT64_C(17);
  if (t181) goto b98; else goto b97;
b86: ;
  t161 = l29;
  t162 = necrosis_bootstrap_rite_194(t161);
  t163 = !t162;
  l30 = t163;
  goto b88;
b87: ;
  l30 = 0;
  goto b88;
b88: ;
  t164 = l30;
  if (t164) goto b90; else goto b89;
b89: ;
  t165 = l4;
  t166 = t165 == UINT64_C(26);
  if (t166) goto b92; else goto b93;
b90: ;
  l31 = 1;
  goto b91;
b91: ;
  t170 = l31;
  if (t170) goto b95; else goto b96;
b92: ;
  t167 = l29;
  t168 = t167 != UINT64_C(3);
  l32 = t168;
  goto b94;
b93: ;
  l32 = 0;
  goto b94;
b94: ;
  t169 = l32;
  l31 = t169;
  goto b91;
b95: ;
  t171 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t172 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t171, (uintptr_t)t172);
  t173 = l0;
  t174 = necrosis_bootstrap_hold(necrosis_rt_display_int(t173));
  necrosis_rt_vec_push_bits(t171, (uintptr_t)t174);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[31]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 30,
      "\072\040\151\156\166\141\154\151\144\040\165\156\141\162\171\040\157\160\145\162\141\156\144\040\164\151\163\163\165\145"};
    t175 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t171, (uintptr_t)t175);
  t176 = necrosis_bootstrap_hold(necrosis_rt_format_join(t171));
  necrosis_rt_release(t171);
  necrosis_rt_panic(t176);
b96: ;
  t177 = l29;
  t178 = l0;
  t179 = l1;
  necrosis_bootstrap_rite_193(t177, t178, t179);
  return;
b97: ;
  t182 = l4;
  t183 = t182 == UINT64_C(36);
  l33 = t183;
  goto b99;
b98: ;
  l33 = 1;
  goto b99;
b99: ;
  t184 = l33;
  if (t184) goto b101; else goto b100;
b100: ;
  t185 = l4;
  t186 = t185 == UINT64_C(27);
  l34 = t186;
  goto b102;
b101: ;
  l34 = 1;
  goto b102;
b102: ;
  t187 = l34;
  if (t187) goto b104; else goto b103;
b103: ;
  t188 = l4;
  t189 = t188 == UINT64_C(28);
  l35 = t189;
  goto b105;
b104: ;
  l35 = 1;
  goto b105;
b105: ;
  t190 = l35;
  if (t190) goto b106; else goto b107;
b106: ;
  t191 = l3;
  t192 = t191 == UINT64_C(6);
  l36 = t192;
  goto b108;
b107: ;
  l36 = 0;
  goto b108;
b108: ;
  t193 = l36;
  if (t193) goto b109; else goto b110;
b109: ;
  t194 = l4;
  t195 = l0;
  t196 = necrosis_bootstrap_rite_195(t194, t195);
  t197 = l0;
  t198 = l1;
  necrosis_bootstrap_rite_193(t196, t197, t198);
  return;
b110: ;
  t199 = l4;
  t200 = t199 == UINT64_C(16);
  if (t200) goto b111; else goto b112;
b111: ;
  t201 = l3;
  t202 = t201 == UINT64_C(5);
  l37 = t202;
  goto b113;
b112: ;
  l37 = 0;
  goto b113;
b113: ;
  t203 = l37;
  if (t203) goto b114; else goto b115;
b114: ;
  t204 = UINT64_C(0) - UINT64_C(1);
  t205 = l0;
  t206 = necrosis_bootstrap_rite_199(UINT64_C(4), t204, t205);
  t207 = l0;
  t208 = necrosis_bootstrap_rite_208(t206, t207);
  t209 = necrosis_bootstrap_rite_125(t208);
  l38 = t209;
  t210 = l38;
  t211 = t210 == UINT64_C(0);
  if (t211) goto b116; else goto b117;
b115: ;
  t225 = l4;
  t226 = t225 == UINT64_C(31);
  if (t226) goto b121; else goto b122;
b116: ;
  t212 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t213 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t212, (uintptr_t)t213);
  t214 = l0;
  t215 = necrosis_bootstrap_hold(necrosis_rt_display_int(t214));
  necrosis_rt_vec_push_bits(t212, (uintptr_t)t215);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[42]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 41,
      "\072\040\154\157\143\141\154\040\164\151\163\163\165\145\040\143\141\156\156\157\164\040\142\145\040\155\165\164\141\142\154\171"
      "\040\142\157\162\162\157\167\145\144"};
    t216 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t212, (uintptr_t)t216);
  t217 = necrosis_bootstrap_hold(necrosis_rt_format_join(t212));
  necrosis_rt_release(t212);
  necrosis_rt_panic(t217);
b117: ;
  t218 = l38;
  t219 = l0;
  t220 = l1;
  necrosis_bootstrap_rite_193(t218, t219, t220);
  t221 = l2;
  if (t221) goto b118; else goto b119;
b118: ;
  t222 = UINT64_C(0) - UINT64_C(1);
  t223 = l0;
  t224 = necrosis_bootstrap_rite_199(UINT64_C(3), t222, t223);
  necrosis_bootstrap_rite_52(t224);
  goto b120;
b119: ;
  goto b120;
b120: ;
  return;
b121: ;
  t227 = l3;
  t228 = t227 == UINT64_C(5);
  l39 = t228;
  goto b123;
b122: ;
  l39 = 0;
  goto b123;
b123: ;
  t229 = l39;
  if (t229) goto b124; else goto b125;
b124: ;
  t230 = l0;
  t231 = necrosis_bootstrap_rite_211(UINT64_C(4), t230);
  l40 = t231;
  t232 = l40;
  t233 = necrosis_bootstrap_signed_value(t232) > necrosis_bootstrap_signed_value(UINT64_C(6));
  if (t233) goto b126; else goto b127;
b125: ;
  t247 = l4;
  t248 = t247 == UINT64_C(32);
  if (t248) goto b131; else goto b132;
b126: ;
  t234 = l40;
  t235 = necrosis_bootstrap_rite_126(t234);
  t236 = t235 != UINT64_C(0);
  l41 = t236;
  goto b128;
b127: ;
  l41 = 0;
  goto b128;
b128: ;
  t237 = l41;
  if (t237) goto b129; else goto b130;
b129: ;
  t238 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t239 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t238, (uintptr_t)t239);
  t240 = l0;
  t241 = necrosis_bootstrap_hold(necrosis_rt_display_int(t240));
  necrosis_rt_vec_push_bits(t238, (uintptr_t)t241);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[41]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 40,
      "\072\040\141\040\162\145\146\145\162\145\156\143\145\144\040\157\167\156\145\162\040\162\145\161\165\151\162\145\163\040\162\145"
      "\141\144\137\157\167\156\145\144"};
    t242 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t238, (uintptr_t)t242);
  t243 = necrosis_bootstrap_hold(necrosis_rt_format_join(t238));
  necrosis_rt_release(t238);
  necrosis_rt_panic(t243);
b130: ;
  t244 = l40;
  t245 = l0;
  t246 = l1;
  necrosis_bootstrap_rite_193(t244, t245, t246);
  return;
b131: ;
  t249 = l3;
  t250 = t249 == UINT64_C(5);
  l42 = t250;
  goto b133;
b132: ;
  l42 = 0;
  goto b133;
b133: ;
  t251 = l42;
  if (t251) goto b134; else goto b135;
b134: ;
  t252 = UINT64_C(0) - UINT64_C(1);
  t253 = l0;
  t254 = necrosis_bootstrap_rite_199(UINT64_C(4), t252, t253);
  l43 = t254;
  t255 = l43;
  t256 = l0;
  t257 = necrosis_bootstrap_rite_208(t255, t256);
  l44 = t257;
  t258 = l44;
  t259 = l0;
  t260 = necrosis_bootstrap_rite_209(t258, t259);
  l45 = t260;
  t261 = l43;
  necrosis_bootstrap_rite_31(t261);
  t262 = l44;
  t263 = l0;
  t264 = l1;
  necrosis_bootstrap_rite_193(t262, t263, t264);
  return;
b135: ;
  t265 = l4;
  t266 = t265 == UINT64_C(33);
  if (t266) goto b136; else goto b137;
b136: ;
  t267 = l3;
  t268 = t267 == UINT64_C(5);
  l46 = t268;
  goto b138;
b137: ;
  l46 = 0;
  goto b138;
b138: ;
  t269 = l46;
  if (t269) goto b139; else goto b140;
b139: ;
  t270 = l0;
  t271 = necrosis_bootstrap_rite_210(UINT64_C(4), t270, 1);
  t272 = l0;
  t273 = l1;
  necrosis_bootstrap_rite_193(t271, t272, t273);
  return;
b140: ;
  t274 = l4;
  t275 = t274 == UINT64_C(19);
  if (t275) goto b141; else goto b142;
b141: ;
  t276 = l3;
  t277 = necrosis_bootstrap_signed_value(t276) >= necrosis_bootstrap_signed_value(UINT64_C(5));
  l47 = t277;
  goto b143;
b142: ;
  l47 = 0;
  goto b143;
b143: ;
  t278 = l47;
  if (t278) goto b144; else goto b145;
b144: ;
  t279 = l0;
  t280 = l2;
  t281 = necrosis_bootstrap_rite_207(t279, t280);
  l48 = t281;
  t282 = necrosis_bootstrap_rite_116(UINT64_C(3));
  t283 = t282 != UINT64_C(30);
  if (t283) goto b146; else goto b147;
b145: ;
  t287 = l4;
  t288 = t287 == UINT64_C(18);
  if (t288) goto b149; else goto b150;
b146: ;
  t284 = l48;
  t285 = l0;
  t286 = l1;
  necrosis_bootstrap_rite_193(t284, t285, t286);
  goto b148;
b147: ;
  goto b148;
b148: ;
  return;
b149: ;
  t289 = l3;
  t290 = t289 == UINT64_C(7);
  if (t290) goto b153; else goto b152;
b150: ;
  l49 = 0;
  goto b151;
b151: ;
  t294 = l49;
  if (t294) goto b156; else goto b155;
b152: ;
  t291 = l3;
  t292 = t291 == UINT64_C(8);
  l50 = t292;
  goto b154;
b153: ;
  l50 = 1;
  goto b154;
b154: ;
  t293 = l50;
  l49 = t293;
  goto b151;
b155: ;
  t295 = l4;
  t296 = t295 == UINT64_C(20);
  if (t296) goto b158; else goto b159;
b156: ;
  l51 = 1;
  goto b157;
b157: ;
  t303 = l51;
  if (t303) goto b164; else goto b165;
b158: ;
  t297 = l3;
  t298 = necrosis_bootstrap_signed_value(t297) >= necrosis_bootstrap_signed_value(UINT64_C(6));
  l52 = t298;
  goto b160;
b159: ;
  l52 = 0;
  goto b160;
b160: ;
  t299 = l52;
  if (t299) goto b161; else goto b162;
b161: ;
  t300 = l3;
  t301 = necrosis_bootstrap_signed_value(t300) <= necrosis_bootstrap_signed_value(UINT64_C(8));
  l53 = t301;
  goto b163;
b162: ;
  l53 = 0;
  goto b163;
b163: ;
  t302 = l53;
  l51 = t302;
  goto b157;
b164: ;
  t304 = l0;
  t305 = necrosis_bootstrap_rite_210(UINT64_C(4), t304, 1);
  l54 = t305;
  t306 = l0;
  t307 = necrosis_bootstrap_rite_204(t306);
  l55 = t307;
  l56 = UINT64_C(1);
  l57 = UINT64_C(1);
  t308 = l4;
  t309 = t308 == UINT64_C(18);
  if (t309) goto b166; else goto b167;
b165: ;
  t336 = l4;
  t337 = necrosis_bootstrap_signed_value(t336) < necrosis_bootstrap_signed_value(UINT64_C(15));
  if (t337) goto b178; else goto b177;
b166: ;
  l56 = UINT64_C(2);
  t310 = necrosis_bootstrap_rite_116(UINT64_C(6));
  t311 = t310 != UINT64_C(30);
  if (t311) goto b168; else goto b169;
b167: ;
  t314 = l0;
  t315 = necrosis_bootstrap_rite_205(UINT64_C(6), t314);
  l57 = t315;
  goto b171;
b168: ;
  t312 = l0;
  t313 = necrosis_bootstrap_rite_191(UINT64_C(6), t312);
  l57 = t313;
  goto b170;
b169: ;
  goto b170;
b170: ;
  goto b171;
b171: ;
  t316 = l0;
  t317 = necrosis_bootstrap_rite_205(UINT64_C(7), t316);
  l58 = t317;
  t318 = l56;
  t319 = l55;
  t320 = l54;
  t321 = l57;
  t322 = l58;
  t323 = necrosis_bootstrap_rite_136(t318, UINT64_C(5), t319, t320, t321, t322);
  t324 = t323 == UINT64_C(0);
  if (t324) goto b172; else goto b173;
b172: ;
  t325 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t326 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t325, (uintptr_t)t326);
  t327 = l0;
  t328 = necrosis_bootstrap_hold(necrosis_rt_display_int(t327));
  necrosis_rt_vec_push_bits(t325, (uintptr_t)t328);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[36]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 35,
      "\072\040\151\156\166\141\154\151\144\040\157\167\156\145\144\040\157\160\145\162\141\164\151\157\156\040\163\151\147\156\141\164"
      "\165\162\145"};
    t329 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t325, (uintptr_t)t329);
  t330 = necrosis_bootstrap_hold(necrosis_rt_format_join(t325));
  necrosis_rt_release(t325);
  necrosis_rt_panic(t330);
b173: ;
  t331 = l55;
  t332 = t331 != UINT64_C(1);
  if (t332) goto b174; else goto b175;
b174: ;
  t333 = l55;
  t334 = l0;
  t335 = l1;
  necrosis_bootstrap_rite_193(t333, t334, t335);
  goto b176;
b175: ;
  goto b176;
b176: ;
  return;
b177: ;
  t338 = l4;
  t339 = t338 == UINT64_C(21);
  l59 = t339;
  goto b179;
b178: ;
  l59 = 1;
  goto b179;
b179: ;
  t340 = l59;
  if (t340) goto b181; else goto b180;
b180: ;
  t341 = l4;
  t342 = t341 == UINT64_C(30);
  l60 = t342;
  goto b182;
b181: ;
  l60 = 1;
  goto b182;
b182: ;
  t343 = l60;
  if (t343) goto b183; else goto b184;
b183: ;
  t344 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t345 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t344, (uintptr_t)t345);
  t346 = l0;
  t347 = necrosis_bootstrap_hold(necrosis_rt_display_int(t346));
  necrosis_rt_vec_push_bits(t344, (uintptr_t)t347);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[22]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 21,
      "\072\040\165\156\153\156\157\167\156\040\151\156\163\164\162\165\143\164\151\157\156"};
    t348 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t344, (uintptr_t)t348);
  t349 = necrosis_bootstrap_hold(necrosis_rt_format_join(t344));
  necrosis_rt_release(t344);
  necrosis_rt_panic(t349);
b184: ;
  t350 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t351 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t350, (uintptr_t)t351);
  t352 = l0;
  t353 = necrosis_bootstrap_hold(necrosis_rt_display_int(t352));
  necrosis_rt_vec_push_bits(t350, (uintptr_t)t353);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[26]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 25,
      "\072\040\167\162\157\156\147\040\151\156\163\164\162\165\143\164\151\157\156\040\141\162\151\164\171"};
    t354 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t350, (uintptr_t)t354);
  t355 = necrosis_bootstrap_hold(necrosis_rt_format_join(t350));
  necrosis_rt_release(t350);
  necrosis_rt_panic(t355);
}
static void necrosis_bootstrap_rite_214(uint64_t l0, uint64_t l1, uint64_t * l2) {
  uint64_t l3;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  void * t6;
  void * t7;
  uint64_t t8;
  void * t9;
  void * t10;
  void * t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t * t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t * t18;
  t0 = l0;
  t1 = UINT64_C(0) - UINT64_C(1);
  t2 = l1;
  t3 = necrosis_bootstrap_rite_199(t0, t1, t2);
  l3 = t3;
  t4 = l3;
  t5 = t4 == UINT64_C(0);
  if (t5) goto b1; else goto b2;
b1: ;
  t6 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t7 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t6, (uintptr_t)t7);
  t8 = l1;
  t9 = necrosis_bootstrap_hold(necrosis_rt_display_int(t8));
  necrosis_rt_vec_push_bits(t6, (uintptr_t)t9);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[30]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 29,
      "\072\040\145\144\147\145\040\145\156\164\145\162\163\040\164\150\145\040\145\156\164\162\171\040\142\154\157\143\153"};
    t10 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t6, (uintptr_t)t10);
  t11 = necrosis_bootstrap_hold(necrosis_rt_format_join(t6));
  necrosis_rt_release(t6);
  necrosis_rt_panic(t11);
b2: ;
  t12 = l3;
  necrosis_bootstrap_rite_25(t12);
  t13 = l3;
  t14 = l2;
  t15 = *t14;
  t16 = necrosis_bootstrap_signed_value(t13) > necrosis_bootstrap_signed_value(t15);
  if (t16) goto b3; else goto b4;
b3: ;
  t17 = l3;
  t18 = l2;
  *t18 = t17;
  goto b5;
b4: ;
  goto b5;
b5: ;
  return;
}
static void necrosis_bootstrap_rite_215(uint64_t l0, uint64_t l1, uint64_t l2, uint64_t * l3) {
  uint64_t l4;
  uint64_t l5;
  uint64_t l6;
  uint64_t l7;
  uint64_t l8;
  uint64_t l9;
  uint64_t l10;
  uint64_t l11;
  uint64_t l12;
  uint64_t l13;
  uint64_t l14;
  uint64_t l15;
  uint64_t l16;
  uint64_t l17;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t t24;
  uint64_t t25;
  uint64_t t26;
  uint64_t t27;
  uint64_t t28;
  uint64_t t29;
  uint64_t t30;
  uint64_t t31;
  uint64_t t32;
  uint64_t t33;
  uint64_t t34;
  uint64_t t35;
  uint64_t t36;
  uint64_t t37;
  uint64_t t38;
  uint64_t t39;
  uint64_t t40;
  uint64_t t41;
  uint64_t t42;
  uint64_t t43;
  uint64_t t44;
  uint64_t t45;
  uint64_t t46;
  uint64_t t47;
  uint64_t t48;
  uint64_t t49;
  uint64_t t50;
  uint64_t * t51;
  uint64_t t52;
  uint64_t t53;
  uint64_t t54;
  uint64_t t55;
  uint64_t t56;
  uint64_t t57;
  uint64_t t58;
  uint64_t t59;
  uint64_t t60;
  uint64_t * t61;
  uint64_t t62;
  uint64_t * t63;
  uint64_t t64;
  uint64_t t65;
  uint64_t t66;
  uint64_t t67;
  uint64_t t68;
  uint64_t t69;
  uint64_t t70;
  uint64_t t71;
  uint64_t t72;
  uint64_t t73;
  uint64_t t74;
  uint64_t t75;
  uint64_t t76;
  uint64_t t77;
  uint64_t t78;
  uint64_t t79;
  void * t80;
  void * t81;
  uint64_t t82;
  void * t83;
  void * t84;
  void * t85;
  uint64_t t86;
  uint64_t t87;
  uint64_t t88;
  void * t89;
  void * t90;
  uint64_t t91;
  void * t92;
  void * t93;
  void * t94;
  uint64_t t95;
  uint64_t * t96;
  uint64_t t97;
  uint64_t t98;
  uint64_t t99;
  uint64_t t100;
  uint64_t t101;
  uint64_t t102;
  uint64_t * t103;
  uint64_t t104;
  uint64_t t105;
  uint64_t t106;
  uint64_t t107;
  uint64_t t108;
  uint64_t t109;
  uint64_t t110;
  void * t111;
  void * t112;
  uint64_t t113;
  void * t114;
  void * t115;
  void * t116;
  void * t117;
  void * t118;
  uint64_t t119;
  void * t120;
  void * t121;
  void * t122;
  t0 = necrosis_bootstrap_rite_115();
  l4 = t0;
  t1 = l0;
  t2 = t1 == UINT64_C(9);
  if (t2) goto b1; else goto b2;
b1: ;
  t3 = l4;
  t4 = t3 == UINT64_C(1);
  l5 = t4;
  goto b3;
b2: ;
  l5 = 0;
  goto b3;
b3: ;
  t5 = l5;
  if (t5) goto b4; else goto b5;
b4: ;
  return;
b5: ;
  t6 = l0;
  t7 = t6 == UINT64_C(10);
  if (t7) goto b6; else goto b7;
b6: ;
  t8 = l4;
  t9 = t8 == UINT64_C(2);
  l6 = t9;
  goto b8;
b7: ;
  l6 = 0;
  goto b8;
b8: ;
  t10 = l6;
  if (t10) goto b9; else goto b10;
b9: ;
  t11 = l2;
  t12 = necrosis_bootstrap_rite_191(UINT64_C(1), t11);
  t13 = l2;
  necrosis_bootstrap_rite_192(t12, UINT64_C(6), t13);
  return;
b10: ;
  t14 = l0;
  t15 = t14 == UINT64_C(11);
  if (t15) goto b11; else goto b12;
b11: ;
  t16 = l4;
  t17 = t16 == UINT64_C(1);
  l7 = t17;
  goto b13;
b12: ;
  l7 = 0;
  goto b13;
b13: ;
  t18 = l7;
  if (t18) goto b14; else goto b15;
b14: ;
  t19 = l1;
  t20 = l2;
  necrosis_bootstrap_rite_192(UINT64_C(1), t19, t20);
  return;
b15: ;
  t21 = l0;
  t22 = t21 == UINT64_C(11);
  if (t22) goto b16; else goto b17;
b16: ;
  t23 = l4;
  t24 = t23 == UINT64_C(2);
  l8 = t24;
  goto b18;
b17: ;
  l8 = 0;
  goto b18;
b18: ;
  t25 = l8;
  if (t25) goto b19; else goto b20;
b19: ;
  t26 = l2;
  t27 = necrosis_bootstrap_rite_191(UINT64_C(1), t26);
  t28 = l1;
  t29 = l2;
  necrosis_bootstrap_rite_192(t27, t28, t29);
  t30 = l1;
  t31 = t30 == UINT64_C(8);
  if (t31) goto b21; else goto b22;
b20: ;
  t45 = l0;
  t46 = t45 == UINT64_C(12);
  if (t46) goto b30; else goto b31;
b21: ;
  t32 = l2;
  t33 = necrosis_bootstrap_rite_212(UINT64_C(1), t32);
  t34 = UINT64_C(0) - UINT64_C(1);
  t35 = l2;
  necrosis_bootstrap_rite_80(t33, t34, UINT64_C(0), UINT64_C(1), t35);
  goto b29;
b22: ;
  t36 = l1;
  t37 = necrosis_bootstrap_signed_value(t36) > necrosis_bootstrap_signed_value(UINT64_C(6));
  if (t37) goto b23; else goto b24;
b23: ;
  t38 = l1;
  t39 = necrosis_bootstrap_rite_124(t38);
  t40 = t39 != UINT64_C(0);
  l9 = t40;
  goto b25;
b24: ;
  l9 = 0;
  goto b25;
b25: ;
  t41 = l9;
  if (t41) goto b26; else goto b27;
b26: ;
  t42 = l2;
  t43 = necrosis_bootstrap_rite_212(UINT64_C(1), t42);
  t44 = l2;
  necrosis_bootstrap_rite_54(t43, t44);
  goto b28;
b27: ;
  goto b28;
b28: ;
  goto b29;
b29: ;
  return;
b30: ;
  t47 = l4;
  t48 = t47 == UINT64_C(2);
  l10 = t48;
  goto b32;
b31: ;
  l10 = 0;
  goto b32;
b32: ;
  t49 = l10;
  if (t49) goto b33; else goto b34;
b33: ;
  t50 = l2;
  t51 = l3;
  necrosis_bootstrap_rite_214(UINT64_C(1), t50, t51);
  return;
b34: ;
  t52 = l0;
  t53 = t52 == UINT64_C(13);
  if (t53) goto b35; else goto b36;
b35: ;
  t54 = l4;
  t55 = t54 == UINT64_C(4);
  l11 = t55;
  goto b37;
b36: ;
  l11 = 0;
  goto b37;
b37: ;
  t56 = l11;
  if (t56) goto b38; else goto b39;
b38: ;
  t57 = l2;
  t58 = necrosis_bootstrap_rite_191(UINT64_C(1), t57);
  t59 = l2;
  necrosis_bootstrap_rite_192(t58, UINT64_C(3), t59);
  t60 = l2;
  t61 = l3;
  necrosis_bootstrap_rite_214(UINT64_C(2), t60, t61);
  t62 = l2;
  t63 = l3;
  necrosis_bootstrap_rite_214(UINT64_C(3), t62, t63);
  return;
b39: ;
  t64 = l0;
  t65 = t64 == UINT64_C(14);
  if (t65) goto b40; else goto b41;
b40: ;
  t66 = l4;
  t67 = necrosis_bootstrap_signed_value(t66) >= necrosis_bootstrap_signed_value(UINT64_C(3));
  l12 = t67;
  goto b42;
b41: ;
  l12 = 0;
  goto b42;
b42: ;
  t68 = l12;
  if (t68) goto b43; else goto b44;
b43: ;
  t69 = l4;
  t70 = necrosis_rt_rem(t69, UINT64_C(2));
  t71 = t70 == UINT64_C(1);
  l13 = t71;
  goto b45;
b44: ;
  l13 = 0;
  goto b45;
b45: ;
  t72 = l13;
  if (t72) goto b46; else goto b47;
b46: ;
  t73 = l2;
  t74 = necrosis_bootstrap_rite_191(UINT64_C(1), t73);
  l14 = t74;
  t75 = l14;
  t76 = t75 != UINT64_C(2);
  if (t76) goto b48; else goto b49;
b47: ;
  t106 = l0;
  t107 = necrosis_bootstrap_signed_value(t106) < necrosis_bootstrap_signed_value(UINT64_C(9));
  if (t107) goto b59; else goto b58;
b48: ;
  t77 = l14;
  t78 = t77 != UINT64_C(3);
  l15 = t78;
  goto b50;
b49: ;
  l15 = 0;
  goto b50;
b50: ;
  t79 = l15;
  if (t79) goto b51; else goto b52;
b51: ;
  t80 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t81 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t80, (uintptr_t)t81);
  t82 = l2;
  t83 = necrosis_bootstrap_hold(necrosis_rt_display_int(t82));
  necrosis_rt_vec_push_bits(t80, (uintptr_t)t83);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[24]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 23,
      "\072\040\151\156\166\141\154\151\144\040\163\167\151\164\143\150\040\164\151\163\163\165\145"};
    t84 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t80, (uintptr_t)t84);
  t85 = necrosis_bootstrap_hold(necrosis_rt_format_join(t80));
  necrosis_rt_release(t80);
  necrosis_rt_panic(t85);
b52: ;
  t86 = l14;
  t87 = necrosis_bootstrap_rite_96(t86);
  t88 = t87 != UINT64_C(1);
  if (t88) goto b53; else goto b54;
b53: ;
  t89 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t90 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t89, (uintptr_t)t90);
  t91 = l2;
  t92 = necrosis_bootstrap_hold(necrosis_rt_display_int(t91));
  necrosis_rt_vec_push_bits(t89, (uintptr_t)t92);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[34]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 33,
      "\072\040\151\156\166\141\154\151\144\040\157\162\040\144\165\160\154\151\143\141\164\145\040\163\167\151\164\143\150\040\153\145"
      "\171"};
    t93 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t89, (uintptr_t)t93);
  t94 = necrosis_bootstrap_hold(necrosis_rt_format_join(t89));
  necrosis_rt_release(t89);
  necrosis_rt_panic(t94);
b54: ;
  t95 = l2;
  t96 = l3;
  necrosis_bootstrap_rite_214(UINT64_C(2), t95, t96);
  l16 = UINT64_C(3);
  goto b55;
b55: ;
  t97 = l16;
  t98 = l4;
  t99 = necrosis_bootstrap_signed_value(t97) < necrosis_bootstrap_signed_value(t98);
  if (t99) goto b56; else goto b57;
b56: ;
  t100 = l16;
  t101 = t100 + UINT64_C(1);
  t102 = l2;
  t103 = l3;
  necrosis_bootstrap_rite_214(t101, t102, t103);
  t104 = l16;
  t105 = t104 + UINT64_C(2);
  l16 = t105;
  goto b55;
b57: ;
  return;
b58: ;
  t108 = l0;
  t109 = necrosis_bootstrap_signed_value(t108) > necrosis_bootstrap_signed_value(UINT64_C(14));
  l17 = t109;
  goto b60;
b59: ;
  l17 = 1;
  goto b60;
b60: ;
  t110 = l17;
  if (t110) goto b61; else goto b62;
b61: ;
  t111 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t112 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t111, (uintptr_t)t112);
  t113 = l2;
  t114 = necrosis_bootstrap_hold(necrosis_rt_display_int(t113));
  necrosis_rt_vec_push_bits(t111, (uintptr_t)t114);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[21]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 20,
      "\072\040\165\156\153\156\157\167\156\040\164\145\162\155\151\156\141\164\157\162"};
    t115 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t111, (uintptr_t)t115);
  t116 = necrosis_bootstrap_hold(necrosis_rt_format_join(t111));
  necrosis_rt_release(t111);
  necrosis_rt_panic(t116);
b62: ;
  t117 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t118 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t117, (uintptr_t)t118);
  t119 = l2;
  t120 = necrosis_bootstrap_hold(necrosis_rt_display_int(t119));
  necrosis_rt_vec_push_bits(t117, (uintptr_t)t120);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[25]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 24,
      "\072\040\167\162\157\156\147\040\164\145\162\155\151\156\141\164\157\162\040\141\162\151\164\171"};
    t121 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t117, (uintptr_t)t121);
  t122 = necrosis_bootstrap_hold(necrosis_rt_format_join(t117));
  necrosis_rt_release(t117);
  necrosis_rt_panic(t122);
}
static uint64_t necrosis_bootstrap_rite_216(uint64_t l0, uint64_t * l1, uint64_t l2) {
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t l6;
  uint64_t t0;
  uint64_t t1;
  uint64_t * t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  void * t8;
  void * t9;
  uint64_t * t10;
  uint64_t t11;
  void * t12;
  void * t13;
  void * t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  void * t20;
  void * t21;
  uint64_t * t22;
  uint64_t t23;
  void * t24;
  void * t25;
  void * t26;
  uint64_t t27;
  uint64_t t28;
  void * t29;
  void * t30;
  uint64_t * t31;
  uint64_t t32;
  void * t33;
  void * t34;
  void * t35;
  uint64_t * t36;
  uint64_t t37;
  uint64_t t38;
  uint64_t t39;
  uint64_t t40;
  uint64_t t41;
  uint64_t t42;
  uint64_t t43;
  void * t44;
  void * t45;
  uint64_t * t46;
  uint64_t t47;
  void * t48;
  void * t49;
  void * t50;
  uint64_t * t51;
  uint64_t t52;
  uint64_t t53;
  t0 = necrosis_bootstrap_rite_116(UINT64_C(5));
  t1 = t0 == UINT64_C(34);
  l3 = t1;
  t2 = l1;
  t3 = necrosis_bootstrap_rite_197(t2);
  t4 = t3 != UINT64_C(3);
  if (t4) goto b2; else goto b1;
b1: ;
  t5 = necrosis_bootstrap_rite_115();
  t6 = necrosis_bootstrap_signed_value(t5) < necrosis_bootstrap_signed_value(UINT64_C(2));
  l4 = t6;
  goto b3;
b2: ;
  l4 = 1;
  goto b3;
b3: ;
  t7 = l4;
  if (t7) goto b4; else goto b5;
b4: ;
  t8 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t9 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t8, (uintptr_t)t9);
  t10 = l1;
  t11 = *t10;
  t12 = necrosis_bootstrap_hold(necrosis_rt_display_int(t11));
  necrosis_rt_vec_push_bits(t8, (uintptr_t)t12);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[21]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 20,
      "\072\040\145\170\160\145\143\164\145\144\040\162\151\164\145\040\156\141\155\145"};
    t13 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t8, (uintptr_t)t13);
  t14 = necrosis_bootstrap_hold(necrosis_rt_format_join(t8));
  necrosis_rt_release(t8);
  necrosis_rt_panic(t14);
b5: ;
  t15 = l3;
  if (t15) goto b6; else goto b7;
b6: ;
  t16 = l2;
  l5 = t16;
  goto b8;
b7: ;
  l5 = 0;
  goto b8;
b8: ;
  t17 = l5;
  if (t17) goto b9; else goto b10;
b9: ;
  t18 = necrosis_bootstrap_rite_101();
  t19 = t18 == UINT64_C(0);
  if (t19) goto b11; else goto b12;
b10: ;
  goto b15;
b11: ;
  t20 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t21 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t20, (uintptr_t)t21);
  t22 = l1;
  t23 = *t22;
  t24 = necrosis_bootstrap_hold(necrosis_rt_display_int(t23));
  necrosis_rt_vec_push_bits(t20, (uintptr_t)t24);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[36]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 35,
      "\072\040\151\156\166\141\154\151\144\040\157\162\040\162\145\163\145\162\166\145\144\040\103\040\145\170\160\157\162\164\040\156"
      "\141\155\145"};
    t25 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t20, (uintptr_t)t25);
  t26 = necrosis_bootstrap_hold(necrosis_rt_format_join(t20));
  necrosis_rt_release(t20);
  necrosis_rt_panic(t26);
b12: ;
  t27 = necrosis_bootstrap_rite_102();
  t28 = t27 == UINT64_C(0);
  if (t28) goto b13; else goto b14;
b13: ;
  t29 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t30 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t29, (uintptr_t)t30);
  t31 = l1;
  t32 = *t31;
  t33 = necrosis_bootstrap_hold(necrosis_rt_display_int(t32));
  necrosis_rt_vec_push_bits(t29, (uintptr_t)t33);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[31]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 30,
      "\072\040\143\157\165\154\144\040\156\157\164\040\163\141\166\145\040\103\040\145\170\160\157\162\164\040\156\141\155\145"};
    t34 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t29, (uintptr_t)t34);
  t35 = necrosis_bootstrap_hold(necrosis_rt_format_join(t29));
  necrosis_rt_release(t29);
  necrosis_rt_panic(t35);
b14: ;
  goto b15;
b15: ;
  t36 = l1;
  t37 = necrosis_bootstrap_rite_197(t36);
  t38 = t37 != UINT64_C(4);
  if (t38) goto b17; else goto b16;
b16: ;
  t39 = necrosis_bootstrap_rite_115();
  t40 = t39 - UINT64_C(1);
  t41 = l0;
  t42 = necrosis_bootstrap_signed_value(t40) < necrosis_bootstrap_signed_value(t41);
  l6 = t42;
  goto b18;
b17: ;
  l6 = 1;
  goto b18;
b18: ;
  t43 = l6;
  if (t43) goto b19; else goto b20;
b19: ;
  t44 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t45 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t44, (uintptr_t)t45);
  t46 = l1;
  t47 = *t46;
  t48 = necrosis_bootstrap_hold(necrosis_rt_display_int(t47));
  necrosis_rt_vec_push_bits(t44, (uintptr_t)t48);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[23]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 22,
      "\072\040\151\156\166\141\154\151\144\040\154\157\143\141\154\163\040\164\141\142\154\145"};
    t49 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t44, (uintptr_t)t49);
  t50 = necrosis_bootstrap_hold(necrosis_rt_format_join(t44));
  necrosis_rt_release(t44);
  necrosis_rt_panic(t50);
b20: ;
  t51 = l1;
  t52 = *t51;
  t53 = necrosis_bootstrap_rite_189(UINT64_C(0), t52);
  return t53;
}
static uint64_t necrosis_bootstrap_rite_217(uint64_t l0, uint64_t l1, uint64_t * l2) {
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t l6;
  uint64_t l7;
  uint64_t l8;
  uint64_t l9;
  uint64_t l10;
  uint64_t l11;
  uint64_t l12;
  uint64_t l13;
  uint64_t l14;
  uint64_t l15;
  uint64_t l16;
  uint64_t l17;
  uint64_t l18;
  uint64_t l19;
  uint64_t l20;
  uint64_t l21;
  uint64_t l22;
  uint64_t l23;
  uint64_t l24;
  uint64_t l25;
  uint64_t l26;
  uint64_t l27;
  uint64_t l28;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  void * t9;
  void * t10;
  uint64_t * t11;
  uint64_t t12;
  void * t13;
  void * t14;
  void * t15;
  uint64_t t16;
  uint64_t * t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t * t24;
  uint64_t t25;
  uint64_t t26;
  uint64_t * t27;
  uint64_t t28;
  uint64_t t29;
  uint64_t t30;
  uint64_t * t31;
  uint64_t t32;
  uint64_t t33;
  void * t34;
  void * t35;
  uint64_t * t36;
  uint64_t t37;
  void * t38;
  void * t39;
  void * t40;
  uint64_t * t41;
  uint64_t t42;
  uint64_t t43;
  uint64_t t44;
  uint64_t t45;
  uint64_t t46;
  uint64_t t47;
  uint64_t t48;
  uint64_t t49;
  uint64_t t50;
  uint64_t t51;
  uint64_t t52;
  uint64_t t53;
  uint64_t t54;
  uint64_t * t55;
  uint64_t t56;
  uint64_t t57;
  uint64_t t58;
  uint64_t t59;
  uint64_t t60;
  uint64_t t61;
  uint64_t t62;
  uint64_t t63;
  uint64_t * t64;
  uint64_t t65;
  uint64_t * t66;
  uint64_t t67;
  uint64_t t68;
  uint64_t t69;
  uint64_t * t70;
  uint64_t t71;
  uint64_t * t72;
  uint64_t t73;
  uint64_t * t74;
  uint64_t t75;
  uint64_t t76;
  uint64_t t77;
  uint64_t t78;
  uint64_t t79;
  uint64_t t80;
  uint64_t t81;
  uint64_t t82;
  uint64_t t83;
  uint64_t * t84;
  uint64_t t85;
  uint64_t t86;
  uint64_t t87;
  uint64_t t88;
  uint64_t t89;
  uint64_t t90;
  uint64_t t91;
  uint64_t t92;
  uint64_t t93;
  uint64_t t94;
  uint64_t t95;
  uint64_t t96;
  uint64_t t97;
  uint64_t t98;
  uint64_t t99;
  uint64_t t100;
  void * t101;
  void * t102;
  uint64_t * t103;
  uint64_t t104;
  void * t105;
  void * t106;
  void * t107;
  uint64_t t108;
  uint64_t t109;
  uint64_t t110;
  uint64_t t111;
  uint64_t * t112;
  uint64_t t113;
  uint64_t t114;
  uint64_t * t115;
  uint64_t t116;
  uint64_t t117;
  uint64_t t118;
  uint64_t t119;
  uint64_t t120;
  uint64_t * t121;
  uint64_t t122;
  uint64_t * t123;
  uint64_t * t124;
  uint64_t t125;
  uint64_t t126;
  uint64_t t127;
  uint64_t t128;
  uint64_t t129;
  void * t130;
  void * t131;
  uint64_t * t132;
  uint64_t t133;
  void * t134;
  void * t135;
  void * t136;
  uint64_t t137;
  uint64_t t138;
  uint64_t t139;
  uint64_t t140;
  uint64_t t141;
  uint64_t t142;
  uint64_t t143;
  uint64_t t144;
  void * t145;
  void * t146;
  uint64_t * t147;
  uint64_t t148;
  void * t149;
  void * t150;
  void * t151;
  uint64_t t152;
  uint64_t t153;
  uint64_t t154;
  void * t155;
  void * t156;
  uint64_t * t157;
  uint64_t t158;
  void * t159;
  void * t160;
  void * t161;
  uint64_t t162;
  uint64_t t163;
  void * t164;
  void * t165;
  uint64_t * t166;
  uint64_t t167;
  void * t168;
  void * t169;
  void * t170;
  uint64_t * t171;
  uint64_t t172;
  uint64_t t173;
  uint64_t t174;
  t0 = necrosis_bootstrap_rite_116(UINT64_C(5));
  t1 = t0 == UINT64_C(34);
  l3 = t1;
  t2 = l3;
  if (t2) goto b1; else goto b2;
b1: ;
  t3 = l1;
  t4 = t3 != UINT64_C(2);
  l4 = t4;
  goto b3;
b2: ;
  l4 = 0;
  goto b3;
b3: ;
  t5 = l4;
  if (t5) goto b4; else goto b5;
b4: ;
  t6 = l1;
  t7 = t6 != UINT64_C(1);
  l5 = t7;
  goto b6;
b5: ;
  l5 = 0;
  goto b6;
b6: ;
  t8 = l5;
  if (t8) goto b7; else goto b8;
b7: ;
  t9 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t10 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t9, (uintptr_t)t10);
  t11 = l2;
  t12 = *t11;
  t13 = necrosis_bootstrap_hold(necrosis_rt_display_int(t12));
  necrosis_rt_vec_push_bits(t9, (uintptr_t)t13);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[46]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 45,
      "\072\040\103\040\145\170\160\157\162\164\040\162\145\161\165\151\162\145\163\040\141\156\040\151\156\164\145\147\145\162\057\166"
      "\157\151\144\040\163\151\147\156\141\164\165\162\145"};
    t14 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t9, (uintptr_t)t14);
  t15 = necrosis_bootstrap_hold(necrosis_rt_format_join(t9));
  necrosis_rt_release(t9);
  necrosis_rt_panic(t15);
b8: ;
  t16 = l0;
  t17 = l2;
  t18 = necrosis_bootstrap_rite_216(t16, t17, 0);
  l6 = t18;
  t19 = l3;
  if (t19) goto b9; else goto b10;
b9: ;
  t20 = l0;
  l7 = UINT64_C(0);
  goto b11;
b10: ;
  goto b14;
b11: ;
  t21 = l7;
  t22 = necrosis_bootstrap_signed_value(t21) < necrosis_bootstrap_signed_value(t20);
  if (t22) goto b12; else goto b13;
b12: ;
  t23 = l7;
  t24 = l2;
  t25 = *t24;
  t26 = necrosis_bootstrap_rite_190(UINT64_C(0), t23, t25);
  t27 = l2;
  t28 = *t27;
  necrosis_bootstrap_rite_192(t26, UINT64_C(2), t28);
  t29 = l7;
  t30 = t29 + UINT64_C(1);
  l7 = t30;
  goto b11;
b13: ;
  goto b14;
b14: ;
  t31 = l2;
  t32 = necrosis_bootstrap_rite_197(t31);
  t33 = t32 != UINT64_C(5);
  if (t33) goto b15; else goto b16;
b15: ;
  t34 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t35 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t34, (uintptr_t)t35);
  t36 = l2;
  t37 = *t36;
  t38 = necrosis_bootstrap_hold(necrosis_rt_display_int(t37));
  necrosis_rt_vec_push_bits(t34, (uintptr_t)t38);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[23]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 22,
      "\072\040\145\170\160\145\143\164\145\144\040\164\145\155\160\163\040\164\141\142\154\145"};
    t39 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t34, (uintptr_t)t39);
  t40 = necrosis_bootstrap_hold(necrosis_rt_format_join(t34));
  necrosis_rt_release(t34);
  necrosis_rt_panic(t40);
b16: ;
  t41 = l2;
  t42 = *t41;
  t43 = necrosis_bootstrap_rite_189(UINT64_C(1), t42);
  l8 = t43;
  t44 = l8;
  l9 = t44;
  t45 = l1;
  t46 = t45 == UINT64_C(8);
  if (t46) goto b18; else goto b17;
b17: ;
  t47 = l1;
  t48 = necrosis_bootstrap_signed_value(t47) > necrosis_bootstrap_signed_value(UINT64_C(6));
  if (t48) goto b20; else goto b21;
b18: ;
  l10 = 1;
  goto b19;
b19: ;
  t53 = l10;
  l12 = t53;
  t54 = l9;
  necrosis_bootstrap_rite_22(t54);
  l13 = UINT64_C(0);
  l14 = UINT64_C(0);
  t55 = l2;
  t56 = necrosis_bootstrap_rite_197(t55);
  l15 = t56;
  goto b23;
b20: ;
  t49 = l1;
  t50 = necrosis_bootstrap_rite_124(t49);
  t51 = t50 != UINT64_C(0);
  l11 = t51;
  goto b22;
b21: ;
  l11 = 0;
  goto b22;
b22: ;
  t52 = l11;
  l10 = t52;
  goto b19;
b23: ;
  t57 = l15;
  t58 = t57 == UINT64_C(6);
  if (t58) goto b24; else goto b25;
b24: ;
  t59 = necrosis_bootstrap_rite_115();
  t60 = t59 == UINT64_C(1);
  l16 = t60;
  goto b26;
b25: ;
  l16 = 0;
  goto b26;
b26: ;
  t61 = l16;
  if (t61) goto b27; else goto b28;
b27: ;
  necrosis_bootstrap_rite_23();
  t62 = l13;
  t63 = t62 + UINT64_C(1);
  l13 = t63;
  t64 = l2;
  t65 = necrosis_bootstrap_rite_197(t64);
  l15 = t65;
  t66 = l2;
  t67 = *t66;
  l17 = t67;
  goto b29;
b28: ;
  t137 = l15;
  t138 = t137 != UINT64_C(7);
  if (t138) goto b64; else goto b63;
b29: ;
  t68 = l15;
  t69 = t68 == UINT64_C(8);
  if (t69) goto b30; else goto b31;
b30: ;
  t70 = l2;
  t71 = *t70;
  t72 = &l9;
  t73 = l12;
  necrosis_bootstrap_rite_213(t71, t72, t73);
  t74 = l2;
  t75 = necrosis_bootstrap_rite_197(t74);
  l15 = t75;
  goto b29;
b31: ;
  t76 = l15;
  t77 = t76 == UINT64_C(9);
  l18 = t77;
  t78 = l18;
  if (t78) goto b32; else goto b33;
b32: ;
  t79 = l3;
  if (t79) goto b35; else goto b34;
b33: ;
  goto b57;
b34: ;
  t80 = l13;
  t81 = t80 != UINT64_C(1);
  l19 = t81;
  goto b36;
b35: ;
  l19 = 1;
  goto b36;
b36: ;
  t82 = l19;
  if (t82) goto b38; else goto b37;
b37: ;
  t83 = l17;
  t84 = l2;
  t85 = *t84;
  t86 = t83 != t85;
  l20 = t86;
  goto b39;
b38: ;
  l20 = 1;
  goto b39;
b39: ;
  t87 = l20;
  if (t87) goto b41; else goto b40;
b40: ;
  t88 = l8;
  t89 = t88 != UINT64_C(0);
  l21 = t89;
  goto b42;
b41: ;
  l21 = 1;
  goto b42;
b42: ;
  t90 = l21;
  if (t90) goto b44; else goto b43;
b43: ;
  t91 = l6;
  t92 = l0;
  t93 = t91 != t92;
  l22 = t93;
  goto b45;
b44: ;
  l22 = 1;
  goto b45;
b45: ;
  t94 = l22;
  if (t94) goto b47; else goto b46;
b46: ;
  t95 = l1;
  t96 = t95 != UINT64_C(2);
  if (t96) goto b49; else goto b50;
b47: ;
  l23 = 1;
  goto b48;
b48: ;
  t100 = l23;
  if (t100) goto b52; else goto b53;
b49: ;
  t97 = l1;
  t98 = t97 != UINT64_C(1);
  l24 = t98;
  goto b51;
b50: ;
  l24 = 0;
  goto b51;
b51: ;
  t99 = l24;
  l23 = t99;
  goto b48;
b52: ;
  t101 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t102 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t101, (uintptr_t)t102);
  t103 = l2;
  t104 = *t103;
  t105 = necrosis_bootstrap_hold(necrosis_rt_display_int(t104));
  necrosis_rt_vec_push_bits(t101, (uintptr_t)t105);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[65]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 64,
      "\072\040\145\170\164\145\162\156\141\154\040\103\040\162\151\164\145\040\162\145\161\165\151\162\145\163\040\141\156\040\151\156"
      "\164\145\147\145\162\057\166\157\151\144\040\163\151\147\156\141\164\165\162\145\040\141\156\144\040\156\157\040\142\157\144\171"};
    t106 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t101, (uintptr_t)t106);
  t107 = necrosis_bootstrap_hold(necrosis_rt_format_join(t101));
  necrosis_rt_release(t101);
  necrosis_rt_panic(t107);
b53: ;
  t108 = l0;
  l25 = UINT64_C(0);
  goto b54;
b54: ;
  t109 = l25;
  t110 = necrosis_bootstrap_signed_value(t109) < necrosis_bootstrap_signed_value(t108);
  if (t110) goto b55; else goto b56;
b55: ;
  t111 = l25;
  t112 = l2;
  t113 = *t112;
  t114 = necrosis_bootstrap_rite_190(UINT64_C(0), t111, t113);
  t115 = l2;
  t116 = *t115;
  necrosis_bootstrap_rite_192(t114, UINT64_C(2), t116);
  t117 = l25;
  t118 = t117 + UINT64_C(1);
  l25 = t118;
  goto b54;
b56: ;
  goto b57;
b57: ;
  t119 = l15;
  t120 = l1;
  t121 = l2;
  t122 = *t121;
  t123 = &l14;
  necrosis_bootstrap_rite_215(t119, t120, t122, t123);
  t124 = l2;
  t125 = necrosis_bootstrap_rite_197(t124);
  l15 = t125;
  t126 = l18;
  if (t126) goto b58; else goto b59;
b58: ;
  t127 = l15;
  t128 = t127 != UINT64_C(7);
  l26 = t128;
  goto b60;
b59: ;
  l26 = 0;
  goto b60;
b60: ;
  t129 = l26;
  if (t129) goto b61; else goto b62;
b61: ;
  t130 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t131 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t130, (uintptr_t)t131);
  t132 = l2;
  t133 = *t132;
  t134 = necrosis_bootstrap_hold(necrosis_rt_display_int(t133));
  necrosis_rt_vec_push_bits(t130, (uintptr_t)t134);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[42]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 41,
      "\072\040\145\170\164\145\162\156\141\154\040\103\040\162\151\164\145\040\143\141\156\156\157\164\040\150\141\166\145\040\155\157"
      "\162\145\040\142\154\157\143\153\163"};
    t135 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t130, (uintptr_t)t135);
  t136 = necrosis_bootstrap_hold(necrosis_rt_format_join(t130));
  necrosis_rt_release(t130);
  necrosis_rt_panic(t136);
b62: ;
  goto b23;
b63: ;
  t139 = necrosis_bootstrap_rite_115();
  t140 = t139 != UINT64_C(1);
  l27 = t140;
  goto b65;
b64: ;
  l27 = 1;
  goto b65;
b65: ;
  t141 = l27;
  if (t141) goto b67; else goto b66;
b66: ;
  t142 = l13;
  t143 = t142 == UINT64_C(0);
  l28 = t143;
  goto b68;
b67: ;
  l28 = 1;
  goto b68;
b68: ;
  t144 = l28;
  if (t144) goto b69; else goto b70;
b69: ;
  t145 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t146 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t145, (uintptr_t)t146);
  t147 = l2;
  t148 = *t147;
  t149 = necrosis_bootstrap_hold(necrosis_rt_display_int(t148));
  necrosis_rt_vec_push_bits(t145, (uintptr_t)t149);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[24]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 23,
      "\072\040\145\170\160\145\143\164\145\144\040\142\154\157\143\153\040\157\162\040\145\156\144"};
    t150 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t145, (uintptr_t)t150);
  t151 = necrosis_bootstrap_hold(necrosis_rt_format_join(t145));
  necrosis_rt_release(t145);
  necrosis_rt_panic(t151);
b70: ;
  t152 = l14;
  t153 = l13;
  t154 = necrosis_bootstrap_signed_value(t152) >= necrosis_bootstrap_signed_value(t153);
  if (t154) goto b71; else goto b72;
b71: ;
  t155 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t156 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t155, (uintptr_t)t156);
  t157 = l2;
  t158 = *t157;
  t159 = necrosis_bootstrap_hold(necrosis_rt_display_int(t158));
  necrosis_rt_vec_push_bits(t155, (uintptr_t)t159);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[28]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 27,
      "\072\040\142\154\157\143\153\040\164\141\162\147\145\164\040\157\165\164\040\157\146\040\162\141\156\147\145"};
    t160 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t155, (uintptr_t)t160);
  t161 = necrosis_bootstrap_hold(necrosis_rt_format_join(t155));
  necrosis_rt_release(t155);
  necrosis_rt_panic(t161);
b72: ;
  t162 = l9;
  t163 = t162 != UINT64_C(0);
  if (t163) goto b73; else goto b74;
b73: ;
  t164 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t165 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t164, (uintptr_t)t165);
  t166 = l2;
  t167 = *t166;
  t168 = necrosis_bootstrap_hold(necrosis_rt_display_int(t167));
  necrosis_rt_vec_push_bits(t164, (uintptr_t)t168);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[30]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 29,
      "\072\040\164\145\155\160\157\162\141\162\171\040\150\141\163\040\156\157\040\144\145\146\151\156\151\164\151\157\156"};
    t169 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t164, (uintptr_t)t169);
  t170 = necrosis_bootstrap_hold(necrosis_rt_format_join(t164));
  necrosis_rt_release(t164);
  necrosis_rt_panic(t170);
b74: ;
  t171 = l2;
  t172 = *t171;
  t173 = l0;
  necrosis_bootstrap_rite_90(t172, t173);
  t174 = l13;
  return t174;
}
static void necrosis_bootstrap_rite_218(uint64_t * l0) {
  uint64_t l1;
  uint64_t l2;
  uint64_t * t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  void * t9;
  void * t10;
  uint64_t * t11;
  uint64_t t12;
  void * t13;
  void * t14;
  void * t15;
  t0 = l0;
  t1 = necrosis_bootstrap_rite_197(t0);
  t2 = t1 != UINT64_C(1);
  if (t2) goto b2; else goto b1;
b1: ;
  t3 = necrosis_bootstrap_rite_115();
  t4 = t3 != UINT64_C(2);
  l1 = t4;
  goto b3;
b2: ;
  l1 = 1;
  goto b3;
b3: ;
  t5 = l1;
  if (t5) goto b5; else goto b4;
b4: ;
  t6 = necrosis_bootstrap_rite_116(UINT64_C(1));
  t7 = t6 != UINT64_C(21);
  l2 = t7;
  goto b6;
b5: ;
  l2 = 1;
  goto b6;
b6: ;
  t8 = l2;
  if (t8) goto b7; else goto b8;
b7: ;
  t9 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t10 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t9, (uintptr_t)t10);
  t11 = l0;
  t12 = *t11;
  t13 = necrosis_bootstrap_hold(necrosis_rt_display_int(t12));
  necrosis_rt_vec_push_bits(t9, (uintptr_t)t13);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[32]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 31,
      "\072\040\145\170\160\145\143\164\145\144\040\115\111\122\040\146\157\162\155\141\164\040\166\145\162\163\151\157\156\040\061"};
    t14 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t9, (uintptr_t)t14);
  t15 = necrosis_bootstrap_hold(necrosis_rt_format_join(t9));
  necrosis_rt_release(t9);
  necrosis_rt_panic(t15);
b8: ;
  return;
}
static void necrosis_bootstrap_rite_219(void) {
  uint64_t l0;
  uint64_t l1;
  uint64_t l2;
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t l6;
  uint64_t l7;
  uint64_t * t0;
  uint64_t * t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  void * t14;
  void * t15;
  uint64_t t16;
  void * t17;
  void * t18;
  void * t19;
  uint64_t t20;
  uint64_t * t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t t24;
  uint64_t t25;
  uint64_t t26;
  uint64_t t27;
  void * t28;
  void * t29;
  uint64_t t30;
  void * t31;
  void * t32;
  void * t33;
  uint64_t * t34;
  uint64_t t35;
  uint64_t t36;
  uint64_t t37;
  uint64_t t38;
  uint64_t t39;
  uint64_t t40;
  uint64_t * t41;
  uint64_t t42;
  uint64_t * t43;
  uint64_t t44;
  uint64_t t45;
  uint64_t t46;
  void * t47;
  void * t48;
  uint64_t t49;
  void * t50;
  void * t51;
  void * t52;
  uint64_t t53;
  uint64_t t54;
  uint64_t t55;
  void * t56;
  void * t57;
  uint64_t t58;
  void * t59;
  void * t60;
  uint64_t t61;
  void * t62;
  void * t63;
  uint64_t t64;
  uint64_t t65;
  void * t66;
  l0 = UINT64_C(0);
  t0 = &l0;
  necrosis_bootstrap_rite_218(t0);
  t1 = &l0;
  t2 = necrosis_bootstrap_rite_196(t1);
  l1 = t2;
  goto b1;
b1: ;
  t3 = necrosis_bootstrap_rite_115();
  t4 = t3 != UINT64_C(0);
  if (t4) goto b2; else goto b3;
b2: ;
  t5 = l1;
  t6 = l0;
  t7 = necrosis_bootstrap_rite_201(t5, t6);
  l2 = t7;
  t8 = UINT64_C(0) - UINT64_C(1);
  t9 = l0;
  t10 = necrosis_bootstrap_rite_199(UINT64_C(1), t8, t9);
  l3 = t10;
  t11 = necrosis_bootstrap_rite_123(UINT64_C(3));
  l4 = t11;
  t12 = l4;
  t13 = t12 == UINT64_C(0);
  if (t13) goto b4; else goto b5;
b3: ;
  t45 = necrosis_bootstrap_rite_103();
  t46 = t45 == UINT64_C(0);
  if (t46) goto b14; else goto b15;
b4: ;
  t14 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t15 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t14, (uintptr_t)t15);
  t16 = l0;
  t17 = necrosis_bootstrap_hold(necrosis_rt_display_int(t16));
  necrosis_rt_vec_push_bits(t14, (uintptr_t)t17);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[24]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 23,
      "\072\040\151\156\166\141\154\151\144\040\162\145\164\165\162\156\040\164\151\163\163\165\145"};
    t18 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t14, (uintptr_t)t18);
  t19 = necrosis_bootstrap_hold(necrosis_rt_format_join(t14));
  necrosis_rt_release(t14);
  necrosis_rt_panic(t19);
b5: ;
  t20 = l2;
  t21 = &l0;
  t22 = necrosis_bootstrap_rite_216(t20, t21, 1);
  l5 = t22;
  t23 = l3;
  t24 = l2;
  t25 = l4;
  t26 = necrosis_bootstrap_rite_133(t23, t24, t25);
  t27 = t26 == UINT64_C(0);
  if (t27) goto b6; else goto b7;
b6: ;
  t28 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t29 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t28, (uintptr_t)t29);
  t30 = l0;
  t31 = necrosis_bootstrap_hold(necrosis_rt_display_int(t30));
  necrosis_rt_vec_push_bits(t28, (uintptr_t)t31);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[33]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 32,
      "\072\040\143\157\165\154\144\040\156\157\164\040\163\164\157\162\145\040\162\151\164\145\040\163\151\147\156\141\164\165\162\145"};
    t32 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t28, (uintptr_t)t32);
  t33 = necrosis_bootstrap_hold(necrosis_rt_format_join(t28));
  necrosis_rt_release(t28);
  necrosis_rt_panic(t33);
b7: ;
  t34 = &l0;
  t35 = necrosis_bootstrap_rite_197(t34);
  l1 = t35;
  goto b8;
b8: ;
  t36 = l1;
  t37 = t36 != UINT64_C(7);
  if (t37) goto b10; else goto b9;
b9: ;
  t38 = necrosis_bootstrap_rite_115();
  t39 = t38 != UINT64_C(1);
  l6 = t39;
  goto b11;
b10: ;
  l6 = 1;
  goto b11;
b11: ;
  t40 = l6;
  if (t40) goto b12; else goto b13;
b12: ;
  t41 = &l0;
  t42 = necrosis_bootstrap_rite_197(t41);
  l1 = t42;
  goto b8;
b13: ;
  t43 = &l0;
  t44 = necrosis_bootstrap_rite_196(t43);
  l1 = t44;
  goto b1;
b14: ;
  t47 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t48 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t47, (uintptr_t)t48);
  t49 = l0;
  t50 = necrosis_bootstrap_hold(necrosis_rt_display_int(t49));
  necrosis_rt_vec_push_bits(t47, (uintptr_t)t50);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[26]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 25,
      "\072\040\144\165\160\154\151\143\141\164\145\040\103\040\145\170\160\157\162\164\040\156\141\155\145"};
    t51 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t47, (uintptr_t)t51);
  t52 = necrosis_bootstrap_hold(necrosis_rt_format_join(t47));
  necrosis_rt_release(t47);
  necrosis_rt_panic(t52);
b15: ;
  t53 = necrosis_bootstrap_rite_134();
  l7 = t53;
  t54 = l7;
  t55 = necrosis_bootstrap_signed_value(t54) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t55) goto b16; else goto b17;
b16: ;
  t56 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t57 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t56, (uintptr_t)t57);
  t58 = l0;
  t59 = necrosis_bootstrap_hold(necrosis_rt_display_int(t58));
  necrosis_rt_vec_push_bits(t56, (uintptr_t)t59);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[25]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 24,
      "\072\040\144\165\160\154\151\143\141\164\145\040\162\151\164\145\040\163\171\155\142\157\154\040"};
    t60 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t56, (uintptr_t)t60);
  t61 = l7;
  t62 = necrosis_bootstrap_hold(necrosis_rt_display_int(t61));
  necrosis_rt_vec_push_bits(t56, (uintptr_t)t62);
  t63 = necrosis_bootstrap_hold(necrosis_rt_format_join(t56));
  necrosis_rt_release(t56);
  necrosis_rt_panic(t63);
b17: ;
  t64 = necrosis_bootstrap_rite_91();
  t65 = t64 == UINT64_C(0);
  if (t65) goto b18; else goto b19;
b18: ;
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[41]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 40,
      "\115\111\122\072\040\143\157\165\154\144\040\156\157\164\040\141\154\154\157\143\141\164\145\040\142\157\162\162\157\167\040\163"
      "\165\155\155\141\162\151\145\163"};
    t66 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_panic(t66);
b19: ;
  return;
}
static void necrosis_bootstrap_rite_220(void) {
  uint64_t l0;
  uint64_t l1;
  uint64_t l2;
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t * t5;
  uint64_t t6;
  uint64_t t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t * t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  void * t18;
  t0 = necrosis_bootstrap_rite_95();
  l0 = t0;
  goto b1;
b1: ;
  t1 = l0;
  t2 = necrosis_bootstrap_signed_value(t1) > necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t2) goto b2; else goto b3;
b2: ;
  t3 = l0;
  t4 = t3 - UINT64_C(1);
  l1 = t4;
  t5 = &l1;
  t6 = necrosis_bootstrap_rite_197(t5);
  l2 = t6;
  t7 = l2;
  t8 = l1;
  t9 = necrosis_bootstrap_rite_201(t7, t8);
  l3 = t9;
  t10 = necrosis_bootstrap_rite_123(UINT64_C(3));
  l4 = t10;
  t11 = l3;
  t12 = l4;
  t13 = &l1;
  t14 = necrosis_bootstrap_rite_217(t11, t12, t13);
  l5 = t14;
  t15 = necrosis_bootstrap_rite_95();
  l0 = t15;
  goto b1;
b3: ;
  t16 = l0;
  t17 = necrosis_bootstrap_signed_value(t16) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t17) goto b4; else goto b5;
b4: ;
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[42]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 41,
      "\115\111\122\040\151\156\160\165\164\072\040\143\157\165\154\144\040\156\157\164\040\162\145\160\154\141\171\040\142\157\162\162"
      "\157\167\145\144\040\162\151\164\145"};
    t18 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_panic(t18);
b5: ;
  return;
}
static void necrosis_bootstrap_rite_221(void) {
  uint64_t l0;
  uint64_t l1;
  uint64_t l2;
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t l6;
  uint64_t l7;
  uint64_t l8;
  uint64_t l9;
  uint64_t l10;
  uint64_t l11;
  uint64_t l12;
  uint64_t l13;
  uint64_t l14;
  uint64_t l15;
  uint64_t t0;
  uint64_t t1;
  void * t2;
  uint64_t t3;
  uint64_t t4;
  void * t5;
  uint64_t * t6;
  uint64_t * t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t * t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t t24;
  void * t25;
  void * t26;
  uint64_t t27;
  void * t28;
  void * t29;
  void * t30;
  uint64_t * t31;
  uint64_t t32;
  uint64_t t33;
  uint64_t t34;
  uint64_t * t35;
  uint64_t t36;
  uint64_t t37;
  uint64_t t38;
  uint64_t * t39;
  uint64_t t40;
  uint64_t * t41;
  uint64_t t42;
  uint64_t t43;
  uint64_t t44;
  uint64_t t45;
  uint64_t t46;
  uint64_t t47;
  uint64_t t48;
  uint64_t t49;
  void * t50;
  void * t51;
  uint64_t t52;
  void * t53;
  void * t54;
  void * t55;
  uint64_t * t56;
  uint64_t t57;
  uint64_t t58;
  uint64_t t59;
  uint64_t t60;
  uint64_t t61;
  uint64_t t62;
  uint64_t t63;
  void * t64;
  void * t65;
  uint64_t t66;
  void * t67;
  void * t68;
  void * t69;
  uint64_t t70;
  uint64_t t71;
  uint64_t t72;
  uint64_t t73;
  uint64_t t74;
  uint64_t t75;
  uint64_t t76;
  uint64_t t77;
  uint64_t t78;
  void * t79;
  void * t80;
  uint64_t t81;
  void * t82;
  void * t83;
  void * t84;
  uint64_t * t85;
  uint64_t t86;
  uint64_t t87;
  uint64_t t88;
  uint64_t t89;
  void * t90;
  void * t91;
  uint64_t t92;
  void * t93;
  void * t94;
  void * t95;
  uint64_t * t96;
  uint64_t t97;
  uint64_t t98;
  uint64_t t99;
  uint64_t * t100;
  uint64_t t101;
  uint64_t t102;
  uint64_t t103;
  uint64_t t104;
  uint64_t t105;
  uint64_t t106;
  uint64_t t107;
  uint64_t t108;
  void * t109;
  void * t110;
  uint64_t t111;
  void * t112;
  void * t113;
  void * t114;
  uint64_t * t115;
  uint64_t t116;
  uint64_t t117;
  uint64_t t118;
  void * t119;
  t0 = necrosis_bootstrap_rite_99();
  t1 = t0 == UINT64_C(0);
  if (t1) goto b1; else goto b2;
b1: ;
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[64]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 63,
      "\115\111\122\040\103\040\142\141\143\153\145\156\144\072\040\162\145\161\165\151\162\145\163\040\163\165\160\160\157\162\164\145"
      "\144\040\163\151\147\156\141\164\165\162\145\163\040\141\156\144\040\141\156\040\157\165\164\160\165\164\040\146\151\154\145"};
    t2 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_panic(t2);
b2: ;
  t3 = necrosis_bootstrap_rite_131();
  t4 = t3 == UINT64_C(0);
  if (t4) goto b3; else goto b4;
b3: ;
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[50]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 49,
      "\115\111\122\040\151\156\160\165\164\072\040\143\157\165\154\144\040\156\157\164\040\162\145\160\154\141\171\040\163\164\162\145"
      "\141\155\040\146\157\162\040\103\040\145\155\151\163\163\151\157\156"};
    t5 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_panic(t5);
b4: ;
  l0 = UINT64_C(0);
  t6 = &l0;
  necrosis_bootstrap_rite_218(t6);
  t7 = &l0;
  t8 = necrosis_bootstrap_rite_196(t7);
  l1 = t8;
  goto b5;
b5: ;
  t9 = necrosis_bootstrap_rite_115();
  t10 = t9 != UINT64_C(0);
  if (t10) goto b6; else goto b7;
b6: ;
  t11 = l1;
  t12 = l0;
  t13 = necrosis_bootstrap_rite_201(t11, t12);
  l2 = t13;
  t14 = UINT64_C(0) - UINT64_C(1);
  t15 = l0;
  t16 = necrosis_bootstrap_rite_199(UINT64_C(1), t14, t15);
  l3 = t16;
  t17 = necrosis_bootstrap_rite_123(UINT64_C(3));
  l4 = t17;
  t18 = necrosis_bootstrap_rite_116(UINT64_C(5));
  t19 = t18 == UINT64_C(34);
  l5 = t19;
  t20 = &l0;
  t21 = necrosis_bootstrap_rite_197(t20);
  l6 = t21;
  t22 = necrosis_bootstrap_rite_106();
  l7 = t22;
  t23 = necrosis_bootstrap_rite_100();
  t24 = t23 == UINT64_C(0);
  if (t24) goto b8; else goto b9;
b7: ;
  t117 = necrosis_bootstrap_rite_112();
  t118 = t117 == UINT64_C(0);
  if (t118) goto b35; else goto b36;
b8: ;
  t25 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t26 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t25, (uintptr_t)t26);
  t27 = l0;
  t28 = necrosis_bootstrap_hold(necrosis_rt_display_int(t27));
  necrosis_rt_vec_push_bits(t25, (uintptr_t)t28);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[38]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 37,
      "\072\040\143\157\165\154\144\040\156\157\164\040\163\141\166\145\040\145\170\164\145\162\156\141\154\040\163\171\155\142\157\154"
      "\040\156\141\155\145"};
    t29 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t25, (uintptr_t)t29);
  t30 = necrosis_bootstrap_hold(necrosis_rt_format_join(t25));
  necrosis_rt_release(t25);
  necrosis_rt_panic(t30);
b9: ;
  t31 = &l0;
  t32 = necrosis_bootstrap_rite_197(t31);
  l8 = t32;
  t33 = l0;
  t34 = necrosis_bootstrap_rite_189(UINT64_C(0), t33);
  l9 = t34;
  t35 = &l0;
  t36 = necrosis_bootstrap_rite_197(t35);
  l10 = t36;
  t37 = l0;
  t38 = necrosis_bootstrap_rite_189(UINT64_C(1), t37);
  l11 = t38;
  t39 = &l0;
  t40 = necrosis_bootstrap_rite_197(t39);
  l12 = t40;
  t41 = &l0;
  t42 = necrosis_bootstrap_rite_197(t41);
  l1 = t42;
  t43 = l1;
  t44 = t43 == UINT64_C(9);
  if (t44) goto b10; else goto b11;
b10: ;
  t45 = l3;
  t46 = l2;
  t47 = l4;
  t48 = necrosis_bootstrap_rite_105(t45, t46, t47);
  t49 = t48 == UINT64_C(0);
  if (t49) goto b12; else goto b13;
b11: ;
  t58 = l3;
  t59 = l2;
  t60 = l4;
  t61 = l7;
  t62 = necrosis_bootstrap_rite_107(t58, t59, t60, t61);
  t63 = t62 == UINT64_C(0);
  if (t63) goto b14; else goto b15;
b12: ;
  t50 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t51 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t50, (uintptr_t)t51);
  t52 = l0;
  t53 = necrosis_bootstrap_hold(necrosis_rt_display_int(t52));
  necrosis_rt_vec_push_bits(t50, (uintptr_t)t53);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[40]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 39,
      "\072\040\151\156\166\141\154\151\144\040\157\162\040\162\145\163\145\162\166\145\144\040\145\170\164\145\162\156\141\154\040\103"
      "\040\163\171\155\142\157\154"};
    t54 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t50, (uintptr_t)t54);
  t55 = necrosis_bootstrap_hold(necrosis_rt_format_join(t50));
  necrosis_rt_release(t50);
  necrosis_rt_panic(t55);
b13: ;
  t56 = &l0;
  t57 = necrosis_bootstrap_rite_197(t56);
  l13 = t57;
  goto b34;
b14: ;
  t64 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t65 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t64, (uintptr_t)t65);
  t66 = l0;
  t67 = necrosis_bootstrap_hold(necrosis_rt_display_int(t66));
  necrosis_rt_vec_push_bits(t64, (uintptr_t)t67);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[100]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 99,
      "\072\040\103\040\142\141\143\153\145\156\144\040\162\145\161\165\151\162\145\163\040\163\165\160\160\157\162\164\145\144\040\163"
      "\154\157\164\163\040\141\156\144\040\141\040\163\151\156\147\154\145\040\160\141\162\141\155\145\164\145\162\154\145\163\163\040"
      "\155\141\151\156\040\162\145\164\165\162\156\151\156\147\040\166\157\151\144\054\040\151\156\164\054\040\157\162\040\122\145\163"
      "\165\154\164"};
    t68 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t64, (uintptr_t)t68);
  t69 = necrosis_bootstrap_hold(necrosis_rt_format_join(t64));
  necrosis_rt_release(t64);
  necrosis_rt_panic(t69);
b15: ;
  l14 = UINT64_C(0);
  goto b16;
b16: ;
  t70 = l1;
  t71 = t70 != UINT64_C(7);
  if (t71) goto b17; else goto b18;
b17: ;
  t72 = l14;
  necrosis_bootstrap_rite_108(t72);
  t73 = l14;
  t74 = t73 + UINT64_C(1);
  l14 = t74;
  goto b19;
b18: ;
  necrosis_bootstrap_rite_111();
  t102 = l5;
  if (t102) goto b29; else goto b30;
b19: ;
  t75 = l1;
  t76 = t75 == UINT64_C(8);
  if (t76) goto b20; else goto b21;
b20: ;
  t77 = necrosis_bootstrap_rite_109();
  t78 = t77 == UINT64_C(0);
  if (t78) goto b22; else goto b23;
b21: ;
  t87 = l1;
  t88 = necrosis_bootstrap_rite_110(t87);
  t89 = t88 == UINT64_C(0);
  if (t89) goto b24; else goto b25;
b22: ;
  t79 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t80 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t79, (uintptr_t)t80);
  t81 = l0;
  t82 = necrosis_bootstrap_hold(necrosis_rt_display_int(t81));
  necrosis_rt_vec_push_bits(t79, (uintptr_t)t82);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[36]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 35,
      "\072\040\165\156\163\165\160\160\157\162\164\145\144\040\103\040\142\141\143\153\145\156\144\040\151\156\163\164\162\165\143\164"
      "\151\157\156"};
    t83 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t79, (uintptr_t)t83);
  t84 = necrosis_bootstrap_hold(necrosis_rt_format_join(t79));
  necrosis_rt_release(t79);
  necrosis_rt_panic(t84);
b23: ;
  t85 = &l0;
  t86 = necrosis_bootstrap_rite_197(t85);
  l1 = t86;
  goto b19;
b24: ;
  t90 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t91 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t90, (uintptr_t)t91);
  t92 = l0;
  t93 = necrosis_bootstrap_hold(necrosis_rt_display_int(t92));
  necrosis_rt_vec_push_bits(t90, (uintptr_t)t93);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[35]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 34,
      "\072\040\165\156\163\165\160\160\157\162\164\145\144\040\103\040\142\141\143\153\145\156\144\040\164\145\162\155\151\156\141\164"
      "\157\162"};
    t94 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t90, (uintptr_t)t94);
  t95 = necrosis_bootstrap_hold(necrosis_rt_format_join(t90));
  necrosis_rt_release(t90);
  necrosis_rt_panic(t95);
b25: ;
  t96 = &l0;
  t97 = necrosis_bootstrap_rite_197(t96);
  l1 = t97;
  t98 = l1;
  t99 = t98 == UINT64_C(6);
  if (t99) goto b26; else goto b27;
b26: ;
  t100 = &l0;
  t101 = necrosis_bootstrap_rite_197(t100);
  l1 = t101;
  goto b28;
b27: ;
  goto b28;
b28: ;
  goto b16;
b29: ;
  t103 = l3;
  t104 = l2;
  t105 = l4;
  t106 = necrosis_bootstrap_rite_104(t103, t104, t105);
  t107 = t106 == UINT64_C(0);
  l15 = t107;
  goto b31;
b30: ;
  l15 = 0;
  goto b31;
b31: ;
  t108 = l15;
  if (t108) goto b32; else goto b33;
b32: ;
  t109 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t110 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t109, (uintptr_t)t110);
  t111 = l0;
  t112 = necrosis_bootstrap_hold(necrosis_rt_display_int(t111));
  necrosis_rt_vec_push_bits(t109, (uintptr_t)t112);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[26]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 25,
      "\072\040\143\157\165\154\144\040\156\157\164\040\145\155\151\164\040\103\040\145\170\160\157\162\164"};
    t113 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t109, (uintptr_t)t113);
  t114 = necrosis_bootstrap_hold(necrosis_rt_format_join(t109));
  necrosis_rt_release(t109);
  necrosis_rt_panic(t114);
b33: ;
  goto b34;
b34: ;
  t115 = &l0;
  t116 = necrosis_bootstrap_rite_196(t115);
  l1 = t116;
  goto b5;
b35: ;
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[54]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 53,
      "\115\111\122\040\103\040\142\141\143\153\145\156\144\072\040\155\151\163\163\151\156\147\040\155\141\151\156\040\157\162\040\143"
      "\157\165\154\144\040\156\157\164\040\167\162\151\164\145\040\157\165\164\160\165\164"};
    t119 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_panic(t119);
b36: ;
  return;
}
static void necrosis_bootstrap_rite_222(void) {
  uint64_t l0;
  uint64_t l1;
  uint64_t l2;
  uint64_t l3;
  uint64_t l4;
  uint64_t l5;
  uint64_t l6;
  uint64_t l7;
  uint64_t t0;
  uint64_t t1;
  void * t2;
  uint64_t t3;
  uint64_t t4;
  void * t5;
  uint64_t * t6;
  uint64_t * t7;
  uint64_t t8;
  uint64_t t9;
  uint64_t t10;
  uint64_t t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  uint64_t t24;
  uint64_t t25;
  uint64_t t26;
  uint64_t t27;
  uint64_t t28;
  uint64_t t29;
  void * t30;
  void * t31;
  uint64_t t32;
  void * t33;
  void * t34;
  void * t35;
  uint64_t t36;
  uint64_t t37;
  uint64_t t38;
  uint64_t * t39;
  uint64_t t40;
  uint64_t t41;
  uint64_t t42;
  uint64_t t43;
  uint64_t * t44;
  uint64_t t45;
  uint64_t t46;
  uint64_t t47;
  void * t48;
  uint64_t t49;
  uint64_t t50;
  t0 = necrosis_bootstrap_rite_130();
  t1 = t0 == UINT64_C(0);
  if (t1) goto b1; else goto b2;
b1: ;
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[40]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 39,
      "\115\111\122\040\151\156\160\165\164\072\040\143\157\165\154\144\040\156\157\164\040\157\160\145\156\040\162\145\160\154\141\171"
      "\040\142\165\146\146\145\162"};
    t2 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_panic(t2);
b2: ;
  necrosis_bootstrap_rite_219();
  t3 = necrosis_bootstrap_rite_131();
  t4 = t3 == UINT64_C(0);
  if (t4) goto b3; else goto b4;
b3: ;
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[35]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 34,
      "\115\111\122\040\151\156\160\165\164\072\040\143\157\165\154\144\040\156\157\164\040\162\145\160\154\141\171\040\163\164\162\145"
      "\141\155"};
    t5 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_panic(t5);
b4: ;
  l0 = UINT64_C(0);
  t6 = &l0;
  necrosis_bootstrap_rite_218(t6);
  t7 = &l0;
  t8 = necrosis_bootstrap_rite_196(t7);
  l1 = t8;
  l2 = UINT64_C(0);
  l3 = UINT64_C(0);
  goto b5;
b5: ;
  t9 = necrosis_bootstrap_rite_115();
  t10 = t9 != UINT64_C(0);
  if (t10) goto b6; else goto b7;
b6: ;
  t11 = l1;
  t12 = l0;
  t13 = necrosis_bootstrap_rite_201(t11, t12);
  l4 = t13;
  t14 = necrosis_bootstrap_rite_123(UINT64_C(3));
  l5 = t14;
  t15 = l5;
  t16 = t15 == UINT64_C(8);
  if (t16) goto b9; else goto b8;
b7: ;
  necrosis_bootstrap_rite_220();
  necrosis_bootstrap_rite_113();
  t46 = necrosis_bootstrap_rite_98();
  t47 = t46 != UINT64_C(0);
  if (t47) goto b19; else goto b20;
b8: ;
  t17 = l5;
  t18 = necrosis_bootstrap_signed_value(t17) > necrosis_bootstrap_signed_value(UINT64_C(6));
  if (t18) goto b11; else goto b12;
b9: ;
  l6 = 1;
  goto b10;
b10: ;
  t23 = l6;
  if (t23) goto b14; else goto b15;
b11: ;
  t19 = l5;
  t20 = necrosis_bootstrap_rite_124(t19);
  t21 = t20 != UINT64_C(0);
  l7 = t21;
  goto b13;
b12: ;
  l7 = 0;
  goto b13;
b13: ;
  t22 = l7;
  l6 = t22;
  goto b10;
b14: ;
  t24 = UINT64_C(0) - UINT64_C(1);
  t25 = l0;
  t26 = necrosis_bootstrap_rite_199(UINT64_C(1), t24, t25);
  t27 = l0;
  t28 = necrosis_bootstrap_rite_92(t26, t27);
  t29 = t28 == UINT64_C(0);
  if (t29) goto b16; else goto b17;
b15: ;
  goto b18;
b16: ;
  t30 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t31 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t30, (uintptr_t)t31);
  t32 = l0;
  t33 = necrosis_bootstrap_hold(necrosis_rt_display_int(t32));
  necrosis_rt_vec_push_bits(t30, (uintptr_t)t33);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[32]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 31,
      "\072\040\143\157\165\154\144\040\156\157\164\040\164\162\141\143\153\040\142\157\162\162\157\167\145\144\040\162\151\164\145"};
    t34 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t30, (uintptr_t)t34);
  t35 = necrosis_bootstrap_hold(necrosis_rt_format_join(t30));
  necrosis_rt_release(t30);
  necrosis_rt_panic(t35);
b17: ;
  goto b18;
b18: ;
  t36 = l3;
  t37 = l4;
  t38 = l5;
  t39 = &l0;
  t40 = necrosis_bootstrap_rite_217(t37, t38, t39);
  t41 = t36 + t40;
  l3 = t41;
  t42 = l2;
  t43 = t42 + UINT64_C(1);
  l2 = t43;
  t44 = &l0;
  t45 = necrosis_bootstrap_rite_196(t44);
  l1 = t45;
  goto b5;
b19: ;
  necrosis_bootstrap_rite_221();
  necrosis_bootstrap_rite_132();
  return;
b20: ;
  necrosis_bootstrap_rite_132();
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[23]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 22,
      "\115\111\122\040\163\164\162\165\143\164\165\162\145\040\141\143\143\145\160\164\145\144"};
    t48 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_print_str(t48);
  necrosis_rt_release(t48);
  t49 = l2;
  necrosis_rt_print_int(t49);
  t50 = l3;
  necrosis_rt_print_int(t50);
  return;
}
int main(int argc, char **argv) {
  necrosis_rt_set_args(argc, argv);
  necrosis_bootstrap_rite_222();
  necrosis_rt_check_owners();
  necrosis_rt_check_live();
  return 0;
}
