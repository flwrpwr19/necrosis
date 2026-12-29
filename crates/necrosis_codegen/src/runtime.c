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

enum { FLOAT_TEXT = 32 };

/* Some C libraries write the sign of a NaN and others do not, so it never shows here. */
static const char *write_float(char bytes[FLOAT_TEXT], uint64_t bits) {
    double value = float_from_bits(bits);
    if (isnan(value)) {
        return "nan";
    }
    snprintf(bytes, FLOAT_TEXT, "%.17g", value);
    return bytes;
}

void necrosis_rt_print_float(uint64_t bits) {
    char bytes[FLOAT_TEXT];
    puts(write_float(bytes, bits));
}

void necrosis_rt_assert_eq_float(uint64_t actual, uint64_t expected) {
    if (float_from_bits(actual) != float_from_bits(expected)) {
        char message[128], got[FLOAT_TEXT], wanted[FLOAT_TEXT];
        snprintf(message, sizeof(message), "lesion: assert_eq failed (got %s, expected %s)",
                 write_float(got, actual), write_float(wanted, expected));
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
