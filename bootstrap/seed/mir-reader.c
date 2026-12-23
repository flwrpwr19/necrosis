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
#define find_uppercase necrosis_private_find_uppercase
#define float_from_bits necrosis_private_float_from_bits
#define float_to_bits necrosis_private_float_to_bits
#define free_blocks necrosis_private_free_blocks
#define is_boundary necrosis_private_is_boundary
#define is_counted necrosis_private_is_counted
#define is_space necrosis_private_is_space
#define live_objects necrosis_private_live_objects
#define map_entry necrosis_private_map_entry
#define map_find necrosis_private_map_find
#define map_grow necrosis_private_map_grow
#define map_hash necrosis_private_map_hash
#define map_key_equal necrosis_private_map_key_equal
#define map_store necrosis_private_map_store
#define new_owner necrosis_private_new_owner
#define next_scalar necrosis_private_next_scalar
#define none necrosis_private_none
#define none_object necrosis_private_none_object
#define object_alloc necrosis_private_object_alloc
#define open_path necrosis_private_open_path
#define option_copy necrosis_private_option_copy
#define overflow necrosis_private_overflow
#define own_copy necrosis_private_own_copy
#define owned_cleanup_registered necrosis_private_owned_cleanup_registered
#define owners necrosis_private_owners
#define push_in_region necrosis_private_push_in_region
#define queue_grow necrosis_private_queue_grow
#define read_owner_copy necrosis_private_read_owner_copy
#define read_text necrosis_private_read_text
#define record_field necrosis_private_record_field
#define release_buffers necrosis_private_release_buffers
#define release_children necrosis_private_release_children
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
#define uppercase_bytes necrosis_private_uppercase_bytes
#define uppercase_table necrosis_private_uppercase_table
#define valid_utf8 necrosis_private_valid_utf8
#define vector_has_index necrosis_private_vector_has_index
#define vector_index necrosis_private_vector_index
#define vector_push necrosis_private_vector_push
#define visit_children necrosis_private_visit_children
#define visit_payload necrosis_private_visit_payload
#define whitespace_table necrosis_private_whitespace_table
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

static void *checked_malloc(size_t size) {
    void *block = malloc(size);
    if (!block) {
        necrosis_rt_lesion_exit("lesion: native allocation failed");
    }
    return block;
}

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

/* A null region selects the reusable block allocator for unowned values. */
static void *buffer_alloc(Region *region, size_t size) {
    return region ? allocate_in_region(region, size) : block_alloc(size);
}

static void buffer_free(Region *region, void *buffer, size_t size) {
    if (!region) {
        block_free(buffer, size);
    }
}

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
static void retain_children(void *value, ObjectKind kind);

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

void necrosis_rt_check_live(void) {
    if (live_objects && getenv("NECROSIS_DEBUG_LEAKS")) {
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

/* Takes over one reference to a counted value. */
static void push_in_region(Region *region, Vector *vector, uint64_t value) {
    if (vector->length == vector->capacity) {
        if (vector->capacity > SIZE_MAX / sizeof(*vector->values) / 2) {
            necrosis_rt_lesion_exit("lesion: vector is too large");
        }
        size_t capacity = vector->capacity ? vector->capacity * 2 : 4;
        uint64_t *values = buffer_alloc(region, capacity * sizeof(*values));
        if (vector->length) {
            memcpy(values, vector->values, vector->length * sizeof(*values));
        }
        buffer_free(region, vector->values, vector->capacity * sizeof(*values));
        vector->values = values;
        vector->capacity = capacity;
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
    return left->length == right->length
        && memcmp(left->bytes, right->bytes, left->length) == 0;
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
    ObjectHeader *pending = NULL;
    release_children(owner->value, owner->kind, &pending);
    release_pending(pending);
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

/* Reads the rest of a stream into a Result, without closing it. */
static void *read_text(FILE *file, const char *invalid) {
    unsigned char *bytes = NULL;
    size_t length = 0;
    size_t capacity = 0;
    unsigned char chunk[4096];
    int error = 0;
    for (;;) {
        size_t count = fread(chunk, 1, sizeof(chunk), file);
        if (count > SIZE_MAX - length) {
            error = EOVERFLOW;
            break;
        }
        if (length + count > capacity) {
            capacity = capacity < SIZE_MAX / 2 && capacity * 2 >= length + count
                ? capacity * 2 : length + count;
            unsigned char *expanded = realloc(bytes, capacity);
            if (!expanded) {
                error = ENOMEM;
                break;
            }
            bytes = expanded;
        }
        if (count) {
            memcpy(bytes + length, chunk, count);
            length += count;
        }
        if (count != sizeof(chunk)) {
            if (ferror(file)) {
                error = errno ? errno : EIO;
            }
            break;
        }
    }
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

void *necrosis_rt_write(const void *path, const void *contents_handle) {
    const String *contents = contents_handle;
    FILE *file = open_path(path, "wb");
    if (!file) {
        return file_error(errno);
    }
    int error = 0;
    if (fwrite(contents->bytes, 1, contents->length, file) != contents->length) {
        error = errno ? errno : EIO;
    }
    if (fclose(file) != 0 && !error) {
        error = errno ? errno : EIO;
    }
    return error ? file_error(error) : necrosis_rt_result_ok(0);
}

/* Included after the object allocator, Vector, and String definitions.
 * Insertions take over one reference to each counted key and value. */

typedef struct {
    int64_t tag;
    uint64_t bits;
} Option;

static const struct {
    ObjectHeader header;
    Option value;
} none_object = {.header = {.count = IMMORTAL, .kind = KIND_OPTION}};
static const Option *const none = &none_object.value;

void *necrosis_rt_own_option(const Option *source) {
    return own_copy(source, sizeof(*source), KIND_OPTION);
}

void *necrosis_rt_read_owned_option(const OwnerAllocation *owner) {
    return read_owner_copy(owner, sizeof(Option));
}

/* Takes over one reference to a counted payload. */
const void *necrosis_rt_option_wrap(int64_t tag, uint64_t bits) {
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
    const Option *option = handle;
    return option->tag != 0;
}

uint64_t necrosis_rt_option_payload(const void *handle, int64_t tag) {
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
    int occupied;
} MapEntry;

typedef struct {
    size_t length;
    size_t capacity;
    MapEntry *entries;
    int64_t key_tag;
    int64_t value_tag;
    Region *region;
} Map;

void *necrosis_rt_map_new(int64_t key_tag, int64_t value_tag) {
    Map *map = object_alloc(sizeof(Map), KIND_MAP);
    *map = (Map){.key_tag = key_tag, .value_tag = value_tag};
    return map;
}

static uint64_t map_hash(const Map *map, uint64_t key) {
    if (map->key_tag != PAYLOAD_STR) {
        key ^= key >> 32;
        key *= UINT64_C(0xd6e8feb86659fd93);
        return key ^ (key >> 32);
    }
    const String *string = (const String *)(uintptr_t)key;
    uint64_t hash = UINT64_C(14695981039346656037);
    for (size_t i = 0; i < string->length; i++) {
        hash ^= string->bytes[i];
        hash *= UINT64_C(1099511628211);
    }
    return hash;
}

static int map_key_equal(const Map *map, uint64_t left, uint64_t right) {
    return left == right || (map->key_tag == PAYLOAD_STR &&
        necrosis_rt_str_equal((const void *)(uintptr_t)left, (const void *)(uintptr_t)right));
}

/* Capacity is a power of two and the table always has empty slots. */
static MapEntry *map_entry(const Map *map, uint64_t key) {
    size_t mask = map->capacity - 1;
    size_t index = map_hash(map, key) & mask;
    for (;;) {
        MapEntry *entry = &map->entries[index];
        if (!entry->occupied || map_key_equal(map, entry->key, key)) {
            return entry;
        }
        index = (index + 1) & mask;
    }
}

static void map_grow(Map *map) {
    if (map->capacity > SIZE_MAX / sizeof(MapEntry) / 2) {
        necrosis_rt_lesion_exit("lesion: map is too large");
    }
    Map previous = *map;
    map->capacity = map->capacity ? map->capacity * 2 : 8;
    size_t bytes = map->capacity * sizeof(MapEntry);
    map->entries = buffer_alloc(map->region, bytes);
    memset(map->entries, 0, bytes);
    for (size_t i = 0; i < previous.capacity; i++) {
        MapEntry entry = previous.entries[i];
        if (entry.occupied) {
            *map_entry(map, entry.key) = entry;
        }
    }
    buffer_free(map->region, previous.entries, previous.capacity * sizeof(MapEntry));
}

static int64_t map_store(Map *map, uint64_t key, uint64_t value) {
    if (!map->capacity) {
        map_grow(map);
    }
    MapEntry *entry = map_entry(map, key);
    if (entry->occupied) {
        uint64_t replaced = entry->value;
        entry->value = value;
        release_payload(map->key_tag, key);
        release_payload(map->value_tag, replaced);
        return 0;
    }
    if (map->length == map->capacity / 2) {
        map_grow(map);
        entry = map_entry(map, key);
    }
    *entry = (MapEntry){.key = key, .value = value, .occupied = 1};
    map->length++;
    return 1;
}

void necrosis_rt_map_insert(void *handle, uint64_t key, uint64_t value) {
    map_store(handle, key, value);
}

static const MapEntry *map_find(const Map *map, uint64_t key) {
    if (!map->capacity) {
        return NULL;
    }
    const MapEntry *entry = map_entry(map, key);
    return entry->occupied ? entry : NULL;
}

const void *necrosis_rt_map_get(const void *handle, uint64_t key, int64_t value_tag) {
    const MapEntry *entry = map_find(handle, key);
    return entry ? option_copy(value_tag, entry->value) : none;
}

int64_t necrosis_rt_map_len(const void *handle) {
    const Map *map = handle;
    return (int64_t)map->length;
}

int64_t necrosis_rt_set_insert(void *handle, uint64_t key) {
    return map_store(handle, key, 0);
}

int64_t necrosis_rt_set_contains(const void *handle, uint64_t key) {
    return map_find(handle, key) != NULL;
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

static void queue_grow(Queue *queue) {
    if (queue->capacity > SIZE_MAX / sizeof(uint64_t) / 2) {
        necrosis_rt_lesion_exit("lesion: queue is too large");
    }
    size_t capacity = queue->capacity ? queue->capacity * 2 : 4;
    uint64_t *values = buffer_alloc(queue->region, capacity * sizeof(uint64_t));
    for (size_t i = 0; i < queue->length; i++) {
        values[i] = queue->values[(queue->head + i) % queue->capacity];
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
    size_t tail = (queue->head + queue->length) % queue->capacity;
    queue->values[tail] = value;
    queue->length++;
}

const void *necrosis_rt_queue_pop_tagged(void *handle, int64_t tag) {
    Queue *queue = handle;
    if (!queue->length) {
        return none;
    }
    uint64_t value = queue->values[queue->head];
    queue->head = (queue->head + 1) % queue->capacity;
    queue->length--;
    return necrosis_rt_option_wrap(tag, value);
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
            copy->values[i] = source->values[(source->head + i) % source->capacity];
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
    String *output = string_alloc(end - start);
    memcpy(output->bytes, input->bytes + start, end - start);
    return output;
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
        const unsigned char *next = memchr(input->bytes + offset, delimiter->bytes[0], candidates);
        if (!next) {
            break;
        }
        offset = (size_t)(next - input->bytes);
        if (memcmp(next, delimiter->bytes, delimiter->length) == 0) {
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

const void *necrosis_rt_display_int(int64_t value) {
    char bytes[32];
    snprintf(bytes, sizeof(bytes), "%" PRId64, value);
    return string_copy(bytes);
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
            if (entry->occupied) {
                visit_payload(map->key_tag, entry->key, visit, pending);
                visit_payload(map->value_tag, entry->value, visit, pending);
            }
        }
        break;
    }
    case KIND_QUEUE: {
        const Queue *queue = value;
        for (size_t i = 0; is_counted(queue->tag) && i < queue->length; i++) {
            uint64_t bits = queue->values[(queue->head + i) % queue->capacity];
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
static inline int64_t necrosis_bootstrap_signed_value(uint64_t bits) {
  int64_t value;
  memcpy(&value, &bits, sizeof(value));
  return value;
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
static uint64_t necrosis_bootstrap_rite_0(void);
static uint64_t necrosis_bootstrap_rite_1(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_2(uint64_t);
static uint64_t necrosis_bootstrap_rite_3(uint64_t);
static uint64_t necrosis_bootstrap_rite_4(void);
static uint64_t necrosis_bootstrap_rite_5(uint64_t);
static uint64_t necrosis_bootstrap_rite_6(void);
static uint64_t necrosis_bootstrap_rite_7(void);
static uint64_t necrosis_bootstrap_rite_8(void);
static uint64_t necrosis_bootstrap_rite_9(void);
static uint64_t necrosis_bootstrap_rite_10(void);
static uint64_t necrosis_bootstrap_rite_11(void);
static uint64_t necrosis_bootstrap_rite_12(void);
static uint64_t necrosis_bootstrap_rite_13(void);
static uint64_t necrosis_bootstrap_rite_14(void);
static uint64_t necrosis_bootstrap_rite_15(uint64_t, uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_16(uint64_t, uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_17(void);
static uint64_t necrosis_bootstrap_rite_18(uint64_t, uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_19(uint64_t);
static uint64_t necrosis_bootstrap_rite_20(void);
static uint64_t necrosis_bootstrap_rite_21(uint64_t);
static void necrosis_bootstrap_rite_22(void);
static uint64_t necrosis_bootstrap_rite_23(void);
static void necrosis_bootstrap_rite_24(void);
static uint64_t necrosis_bootstrap_rite_25(void);
static uint64_t necrosis_bootstrap_rite_26(void);
static uint64_t necrosis_bootstrap_rite_27(uint64_t);
static uint64_t necrosis_bootstrap_rite_28(uint64_t);
static uint64_t necrosis_bootstrap_rite_29(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_30(void);
static uint64_t necrosis_bootstrap_rite_31(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_32(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_33(uint64_t, uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_34(uint64_t);
static uint64_t necrosis_bootstrap_rite_35(uint64_t);
static uint64_t necrosis_bootstrap_rite_36(uint64_t);
static uint64_t necrosis_bootstrap_rite_37(uint64_t);
static uint64_t necrosis_bootstrap_rite_38(uint64_t);
static uint64_t necrosis_bootstrap_rite_39(uint64_t);
static uint64_t necrosis_bootstrap_rite_40(uint64_t);
static uint64_t necrosis_bootstrap_rite_41(void);
static uint64_t necrosis_bootstrap_rite_42(void);
static void necrosis_bootstrap_rite_43(void);
static uint64_t necrosis_bootstrap_rite_44(uint64_t, uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_45(void);
static uint64_t necrosis_bootstrap_rite_46(uint64_t);
static uint64_t necrosis_bootstrap_rite_47(uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_48(uint64_t);
static uint64_t necrosis_bootstrap_rite_49(uint64_t);
static uint64_t necrosis_bootstrap_rite_50(uint64_t);
static uint64_t necrosis_bootstrap_rite_51(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_52(uint64_t, uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_53(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_54(uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_55(uint64_t, uint64_t, uint64_t *);
static uint64_t necrosis_bootstrap_rite_56(uint64_t);
static uint64_t necrosis_bootstrap_rite_57(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_58(uint64_t *);
static uint64_t necrosis_bootstrap_rite_59(uint64_t *);
static uint64_t necrosis_bootstrap_rite_60(uint64_t, uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_61(uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_62(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_63(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_64(uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_65(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_66(uint64_t);
static uint64_t necrosis_bootstrap_rite_67(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_68(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_69(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_70(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_71(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_72(uint64_t, uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_73(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_74(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_75(uint64_t, uint64_t *, uint64_t);
static void necrosis_bootstrap_rite_76(uint64_t, uint64_t, uint64_t *);
static void necrosis_bootstrap_rite_77(uint64_t, uint64_t, uint64_t, uint64_t *);
static uint64_t necrosis_bootstrap_rite_78(uint64_t, uint64_t *, uint64_t);
static uint64_t necrosis_bootstrap_rite_79(uint64_t, uint64_t, uint64_t *);
static void necrosis_bootstrap_rite_80(uint64_t *);
static void necrosis_bootstrap_rite_81(void);
static void necrosis_bootstrap_rite_82(void);
static void necrosis_bootstrap_rite_83(void);
static void necrosis_bootstrap_rite_84(void);
static void necrosis_bootstrap_rite_85(void);
static void necrosis_bootstrap_rite_86(uint64_t);
static uint64_t necrosis_bootstrap_rite_87(uint64_t);
static uint64_t necrosis_bootstrap_rite_88(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_89(uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_90(uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_91(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_92(uint64_t);
static void necrosis_bootstrap_rite_93(void);
static uint64_t necrosis_bootstrap_rite_94(void);
static void necrosis_bootstrap_rite_95(uint64_t);
static void necrosis_bootstrap_rite_96(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_97(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_98(uint64_t, uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_99(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_100(uint64_t);
static void necrosis_bootstrap_rite_101(uint64_t);
static void necrosis_bootstrap_rite_102(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_103(uint64_t);
static void necrosis_bootstrap_rite_104(uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_105(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_106(uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_107(uint64_t, uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_108(uint64_t);
static void necrosis_bootstrap_rite_109(void);
static void necrosis_bootstrap_rite_110(uint64_t);
static uint64_t necrosis_bootstrap_rite_111(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_112(void);
static void necrosis_bootstrap_rite_113(void);
static void necrosis_bootstrap_rite_114(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_115(uint64_t);
static void necrosis_bootstrap_rite_116(uint64_t);
static void necrosis_bootstrap_rite_117(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_118(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_119(uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_120(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_121(uint64_t, uint64_t *);
static void necrosis_bootstrap_rite_122(uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_123(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_124(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_125(uint64_t, uint64_t, uint64_t *);
static void necrosis_bootstrap_rite_126(void);
static void necrosis_bootstrap_rite_127(uint64_t, uint64_t, uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_128(uint64_t, uint64_t, uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_129(uint64_t, uint64_t, uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_130(uint64_t, uint64_t, uint64_t, uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_131(uint64_t);
static void necrosis_bootstrap_rite_132(uint64_t, uint64_t, uint64_t *);
static void necrosis_bootstrap_rite_133(uint64_t, uint64_t);
static void necrosis_bootstrap_rite_134(uint64_t, uint64_t, uint64_t *);
static void necrosis_bootstrap_rite_135(uint64_t, uint64_t, uint64_t, uint64_t);
static void necrosis_bootstrap_rite_136(void);
static void necrosis_bootstrap_rite_137(uint64_t, uint64_t, uint64_t *);
static void necrosis_bootstrap_rite_138(uint64_t);
static void necrosis_bootstrap_rite_139(uint64_t, uint64_t);
static uint64_t necrosis_bootstrap_rite_57(uint64_t l0, uint64_t l1) {
  uint64_t l2;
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
  void * t37;
  void * t38;
  uint64_t t39;
  void * t40;
  void * t41;
  void * t42;
  t0 = l1;
  t1 = necrosis_bootstrap_rite_53(UINT64_C(4), t0);
  l2 = t1;
  t2 = l2;
  t3 = l1;
  t4 = necrosis_bootstrap_rite_53(UINT64_C(5), t3);
  t5 = l1;
  necrosis_bootstrap_rite_54(t2, t4, t5);
  t6 = l0;
  t7 = t6 == UINT64_C(17);
  if (t7) goto b1; else goto b2;
b1: ;
  t8 = l2;
  t9 = necrosis_bootstrap_rite_56(t8);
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
  t13 = t12 == UINT64_C(27);
  if (t13) goto b6; else goto b13;
b6: ;
  t14 = l2;
  t15 = necrosis_bootstrap_rite_56(t14);
  if (t15) goto b8; else goto b7;
b7: ;
  t16 = l2;
  t17 = t16 == UINT64_C(5);
  l5 = t17;
  goto b9;
b8: ;
  l5 = 1;
  goto b9;
b9: ;
  t18 = l5;
  if (t18) goto b11; else goto b10;
b10: ;
  t19 = l2;
  t20 = t19 == UINT64_C(6);
  l6 = t20;
  goto b12;
b11: ;
  l6 = 1;
  goto b12;
b12: ;
  t21 = l6;
  l4 = t21;
  goto b14;
b13: ;
  l4 = 0;
  goto b14;
b14: ;
  t22 = l4;
  if (t22) goto b15; else goto b16;
b15: ;
  return UINT64_C(3);
b16: ;
  t23 = l0;
  t24 = t23 == UINT64_C(28);
  if (t24) goto b17; else goto b27;
b17: ;
  t25 = l2;
  t26 = necrosis_bootstrap_rite_56(t25);
  if (t26) goto b19; else goto b18;
b18: ;
  t27 = l2;
  t28 = t27 == UINT64_C(5);
  l8 = t28;
  goto b20;
b19: ;
  l8 = 1;
  goto b20;
b20: ;
  t29 = l8;
  if (t29) goto b22; else goto b21;
b21: ;
  t30 = l2;
  t31 = t30 == UINT64_C(3);
  l9 = t31;
  goto b23;
b22: ;
  l9 = 1;
  goto b23;
b23: ;
  t32 = l9;
  if (t32) goto b25; else goto b24;
b24: ;
  t33 = l2;
  t34 = t33 == UINT64_C(6);
  l10 = t34;
  goto b26;
b25: ;
  l10 = 1;
  goto b26;
b26: ;
  t35 = l10;
  l7 = t35;
  goto b28;
b27: ;
  l7 = 0;
  goto b28;
b28: ;
  t36 = l7;
  if (t36) goto b29; else goto b30;
b29: ;
  return UINT64_C(3);
b30: ;
  t37 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t38 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t37, (uintptr_t)t38);
  t39 = l1;
  t40 = necrosis_bootstrap_hold(necrosis_rt_display_int(t39));
  necrosis_rt_vec_push_bits(t37, (uintptr_t)t40);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[32]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 31,
      "\072\040\151\156\166\141\154\151\144\040\142\151\156\141\162\171\040\157\160\145\162\141\156\144\040\164\151\163\163\165\145"};
    t41 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t37, (uintptr_t)t41);
  t42 = necrosis_bootstrap_hold(necrosis_rt_format_join(t37));
  necrosis_rt_release(t37);
  necrosis_rt_panic(t42);
}
extern int64_t necrosis_bootstrap_import_44(int64_t, int64_t, int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_add_signature");
static uint64_t necrosis_bootstrap_rite_44(uint64_t l0, uint64_t l1, uint64_t l2) {
  return (uint64_t)necrosis_bootstrap_import_44(necrosis_bootstrap_signed_value(l0), necrosis_bootstrap_signed_value(l1), necrosis_bootstrap_signed_value(l2));
}
extern int64_t necrosis_bootstrap_import_3(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_borrow_argument");
static uint64_t necrosis_bootstrap_rite_3(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_3(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_1(int64_t, int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_borrow_begin");
static uint64_t necrosis_bootstrap_rite_1(uint64_t l0, uint64_t l1) {
  return (uint64_t)necrosis_bootstrap_import_1(necrosis_bootstrap_signed_value(l0), necrosis_bootstrap_signed_value(l1));
}
extern int64_t necrosis_bootstrap_import_2(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_borrow_call");
static uint64_t necrosis_bootstrap_rite_2(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_2(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_0(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_borrow_index");
static uint64_t necrosis_bootstrap_rite_0(void) {
  return (uint64_t)necrosis_bootstrap_import_0();
}
extern int64_t necrosis_bootstrap_import_4(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_borrow_next");
static uint64_t necrosis_bootstrap_rite_4(void) {
  return (uint64_t)necrosis_bootstrap_import_4();
}
extern int64_t necrosis_bootstrap_import_11(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_capture_import_name");
static uint64_t necrosis_bootstrap_rite_11(void) {
  return (uint64_t)necrosis_bootstrap_import_11();
}
extern int64_t necrosis_bootstrap_import_47(int64_t, int64_t, int64_t, int64_t, int64_t, int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_check_intrinsic");
static uint64_t necrosis_bootstrap_rite_47(uint64_t l0, uint64_t l1, uint64_t l2, uint64_t l3, uint64_t l4, uint64_t l5) {
  return (uint64_t)necrosis_bootstrap_import_47(necrosis_bootstrap_signed_value(l0), necrosis_bootstrap_signed_value(l1), necrosis_bootstrap_signed_value(l2), necrosis_bootstrap_signed_value(l3), necrosis_bootstrap_signed_value(l4), necrosis_bootstrap_signed_value(l5));
}
extern void necrosis_bootstrap_import_43(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_close_input");
static void necrosis_bootstrap_rite_43(void) {
  necrosis_bootstrap_import_43();
}
extern int64_t necrosis_bootstrap_import_28(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_colons");
static uint64_t necrosis_bootstrap_rite_28(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_28(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_38(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_counted");
static uint64_t necrosis_bootstrap_rite_38(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_38(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_10(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_emit_begin");
static uint64_t necrosis_bootstrap_rite_10(void) {
  return (uint64_t)necrosis_bootstrap_import_10();
}
extern void necrosis_bootstrap_import_19(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_emit_block");
static void necrosis_bootstrap_rite_19(uint64_t l0) {
  necrosis_bootstrap_import_19(necrosis_bootstrap_signed_value(l0));
}
extern void necrosis_bootstrap_import_22(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_emit_end_rite");
static void necrosis_bootstrap_rite_22(void) {
  necrosis_bootstrap_import_22();
}
extern int64_t necrosis_bootstrap_import_17(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_emit_entry_name");
static uint64_t necrosis_bootstrap_rite_17(void) {
  return (uint64_t)necrosis_bootstrap_import_17();
}
extern int64_t necrosis_bootstrap_import_15(int64_t, int64_t, int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_emit_export");
static uint64_t necrosis_bootstrap_rite_15(uint64_t l0, uint64_t l1, uint64_t l2) {
  return (uint64_t)necrosis_bootstrap_import_15(necrosis_bootstrap_signed_value(l0), necrosis_bootstrap_signed_value(l1), necrosis_bootstrap_signed_value(l2));
}
extern int64_t necrosis_bootstrap_import_23(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_emit_finish");
static uint64_t necrosis_bootstrap_rite_23(void) {
  return (uint64_t)necrosis_bootstrap_import_23();
}
extern int64_t necrosis_bootstrap_import_16(int64_t, int64_t, int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_emit_import");
static uint64_t necrosis_bootstrap_rite_16(uint64_t l0, uint64_t l1, uint64_t l2) {
  return (uint64_t)necrosis_bootstrap_import_16(necrosis_bootstrap_signed_value(l0), necrosis_bootstrap_signed_value(l1), necrosis_bootstrap_signed_value(l2));
}
extern int64_t necrosis_bootstrap_import_20(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_emit_instruction");
static uint64_t necrosis_bootstrap_rite_20(void) {
  return (uint64_t)necrosis_bootstrap_import_20();
}
extern int64_t necrosis_bootstrap_import_7(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_emit_mir_requested");
static uint64_t necrosis_bootstrap_rite_7(void) {
  return (uint64_t)necrosis_bootstrap_import_7();
}
extern int64_t necrosis_bootstrap_import_9(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_emit_requested");
static uint64_t necrosis_bootstrap_rite_9(void) {
  return (uint64_t)necrosis_bootstrap_import_9();
}
extern int64_t necrosis_bootstrap_import_18(int64_t, int64_t, int64_t, int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_emit_rite");
static uint64_t necrosis_bootstrap_rite_18(uint64_t l0, uint64_t l1, uint64_t l2, uint64_t l3) {
  return (uint64_t)necrosis_bootstrap_import_18(necrosis_bootstrap_signed_value(l0), necrosis_bootstrap_signed_value(l1), necrosis_bootstrap_signed_value(l2), necrosis_bootstrap_signed_value(l3));
}
extern int64_t necrosis_bootstrap_import_21(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_emit_terminator");
static uint64_t necrosis_bootstrap_rite_21(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_21(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_8(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_emit_verified_mir");
static uint64_t necrosis_bootstrap_rite_8(void) {
  return (uint64_t)necrosis_bootstrap_import_8();
}
extern int64_t necrosis_bootstrap_import_26(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_field_count");
static uint64_t necrosis_bootstrap_rite_26(void) {
  return (uint64_t)necrosis_bootstrap_import_26();
}
extern void necrosis_bootstrap_import_24(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_flow_close");
static void necrosis_bootstrap_rite_24(void) {
  necrosis_bootstrap_import_24();
}
extern int64_t necrosis_bootstrap_import_13(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_index_export");
static uint64_t necrosis_bootstrap_rite_13(void) {
  return (uint64_t)necrosis_bootstrap_import_13();
}
extern int64_t necrosis_bootstrap_import_30(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_integer");
static uint64_t necrosis_bootstrap_rite_30(void) {
  return (uint64_t)necrosis_bootstrap_import_30();
}
extern int64_t necrosis_bootstrap_import_27(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_keyword");
static uint64_t necrosis_bootstrap_rite_27(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_27(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_25(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_next_line");
static uint64_t necrosis_bootstrap_rite_25(void) {
  return (uint64_t)necrosis_bootstrap_import_25();
}
extern int64_t necrosis_bootstrap_import_39(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_operand");
static uint64_t necrosis_bootstrap_rite_39(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_39(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_37(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_owned_payload");
static uint64_t necrosis_bootstrap_rite_37(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_37(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_29(int64_t, int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_parse_int");
static uint64_t necrosis_bootstrap_rite_29(uint64_t l0, uint64_t l1) {
  return (uint64_t)necrosis_bootstrap_import_29(necrosis_bootstrap_signed_value(l0), necrosis_bootstrap_signed_value(l1));
}
extern int64_t necrosis_bootstrap_import_41(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_prepare_input");
static uint64_t necrosis_bootstrap_rite_41(void) {
  return (uint64_t)necrosis_bootstrap_import_41();
}
extern int64_t necrosis_bootstrap_import_46(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_record_op");
static uint64_t necrosis_bootstrap_rite_46(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_46(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_36(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_reference_for");
static uint64_t necrosis_bootstrap_rite_36(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_36(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_35(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_referent");
static uint64_t necrosis_bootstrap_rite_35(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_35(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_42(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_replay_input");
static uint64_t necrosis_bootstrap_rite_42(void) {
  return (uint64_t)necrosis_bootstrap_import_42();
}
extern int64_t necrosis_bootstrap_import_48(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_rite_callee");
static uint64_t necrosis_bootstrap_rite_48(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_48(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_49(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_select_signature");
static uint64_t necrosis_bootstrap_rite_49(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_49(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_50(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_signature_tag");
static uint64_t necrosis_bootstrap_rite_50(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_50(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_32(int64_t, int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_slot_get");
static uint64_t necrosis_bootstrap_rite_32(uint64_t l0, uint64_t l1) {
  return (uint64_t)necrosis_bootstrap_import_32(necrosis_bootstrap_signed_value(l0), necrosis_bootstrap_signed_value(l1));
}
extern int64_t necrosis_bootstrap_import_31(int64_t, int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_slot_reset");
static uint64_t necrosis_bootstrap_rite_31(uint64_t l0, uint64_t l1) {
  return (uint64_t)necrosis_bootstrap_import_31(necrosis_bootstrap_signed_value(l0), necrosis_bootstrap_signed_value(l1));
}
extern int64_t necrosis_bootstrap_import_33(int64_t, int64_t, int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_slot_set");
static uint64_t necrosis_bootstrap_rite_33(uint64_t l0, uint64_t l1, uint64_t l2) {
  return (uint64_t)necrosis_bootstrap_import_33(necrosis_bootstrap_signed_value(l0), necrosis_bootstrap_signed_value(l1), necrosis_bootstrap_signed_value(l2));
}
extern int64_t necrosis_bootstrap_import_45(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_sort_signatures");
static uint64_t necrosis_bootstrap_rite_45(void) {
  return (uint64_t)necrosis_bootstrap_import_45();
}
extern int64_t necrosis_bootstrap_import_6(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_string_valid");
static uint64_t necrosis_bootstrap_rite_6(void) {
  return (uint64_t)necrosis_bootstrap_import_6();
}
extern int64_t necrosis_bootstrap_import_5(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_switch_keys");
static uint64_t necrosis_bootstrap_rite_5(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_5(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_40(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_through");
static uint64_t necrosis_bootstrap_rite_40(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_40(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_34(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_tissue");
static uint64_t necrosis_bootstrap_rite_34(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_34(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_14(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_unique_exports");
static uint64_t necrosis_bootstrap_rite_14(void) {
  return (uint64_t)necrosis_bootstrap_import_14();
}
extern int64_t necrosis_bootstrap_import_12(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_valid_export_name");
static uint64_t necrosis_bootstrap_rite_12(void) {
  return (uint64_t)necrosis_bootstrap_import_12();
}
static void necrosis_bootstrap_rite_65(uint64_t l0, uint64_t l1) {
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
  t0 = l0;
  l2 = UINT64_C(0);
  l3 = t0;
  goto b1;
b1: ;
  t1 = l2;
  t2 = l3;
  t3 = necrosis_bootstrap_signed_value(t1) < necrosis_bootstrap_signed_value(t2);
  if (t3) goto b2; else goto b4;
b2: ;
  t4 = l2;
  t5 = t4 + UINT64_C(5);
  t6 = l1;
  necrosis_bootstrap_rite_64(t5, t6, 1);
  goto b3;
b3: ;
  t7 = l2;
  t8 = t7 + UINT64_C(1);
  l2 = t8;
  goto b1;
b4: ;
  return;
}
static void necrosis_bootstrap_rite_64(uint64_t l0, uint64_t l1, uint64_t l2) {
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
  t1 = necrosis_bootstrap_rite_39(t0);
  t2 = necrosis_bootstrap_signed_value(t1) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t2) goto b1; else goto b7;
b1: ;
  t3 = necrosis_bootstrap_rite_30();
  l3 = t3;
  t4 = l3;
  t5 = l1;
  t6 = necrosis_bootstrap_rite_52(UINT64_C(1), t4, t5);
  t7 = necrosis_rt_rem(t6, UINT64_C(32768));
  l4 = t7;
  t8 = l4;
  t9 = necrosis_bootstrap_signed_value(t8) > necrosis_bootstrap_signed_value(UINT64_C(6));
  if (t9) goto b2; else goto b3;
b2: ;
  t10 = l4;
  t11 = necrosis_bootstrap_rite_37(t10);
  t12 = t11 != UINT64_C(0);
  l5 = t12;
  goto b4;
b3: ;
  l5 = 0;
  goto b4;
b4: ;
  t13 = l5;
  if (t13) goto b5; else goto b6;
b5: ;
  t14 = l3;
  t15 = l1;
  t16 = l2;
  necrosis_bootstrap_rite_104(t14, t15, t16);
  goto b6;
b6: ;
  goto b7;
b7: ;
  return;
}
static void necrosis_bootstrap_rite_55(uint64_t l0, uint64_t l1, uint64_t * l2) {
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
  void * t7;
  void * t8;
  uint64_t t9;
  void * t10;
  void * t11;
  void * t12;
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
  void * t32;
  void * t33;
  uint64_t t34;
  void * t35;
  void * t36;
  void * t37;
  uint64_t * t38;
  uint64_t t39;
  uint64_t t40;
  uint64_t * t41;
  t0 = l1;
  t1 = necrosis_bootstrap_rite_61(UINT64_C(3), UINT64_C(18446744073709551615), t0);
  l3 = t1;
  t2 = l3;
  t3 = l1;
  t4 = necrosis_bootstrap_rite_52(UINT64_C(1), t2, t3);
  l4 = t4;
  t5 = l4;
  t6 = necrosis_bootstrap_signed_value(t5) >= necrosis_bootstrap_signed_value(UINT64_C(32768));
  if (t6) goto b1; else goto b2;
b1: ;
  t7 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t8 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t7, (uintptr_t)t8);
  t9 = l1;
  t10 = necrosis_bootstrap_hold(necrosis_rt_display_int(t9));
  necrosis_rt_vec_push_bits(t7, (uintptr_t)t10);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[35]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 34,
      "\072\040\164\145\155\160\157\162\141\162\171\040\144\145\146\151\156\145\144\040\155\157\162\145\040\164\150\141\156\040\157\156"
      "\143\145"};
    t11 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t7, (uintptr_t)t11);
  t12 = necrosis_bootstrap_hold(necrosis_rt_format_join(t7));
  necrosis_rt_release(t7);
  necrosis_rt_panic(t12);
b2: ;
  t13 = l0;
  t14 = t13 != UINT64_C(0);
  if (t14) goto b3; else goto b4;
b3: ;
  t15 = l4;
  t16 = l0;
  t17 = l1;
  necrosis_bootstrap_rite_54(t15, t16, t17);
  goto b4;
b4: ;
  t18 = l4;
  t19 = necrosis_bootstrap_signed_value(t18) > necrosis_bootstrap_signed_value(UINT64_C(6));
  if (t19) goto b5; else goto b6;
b5: ;
  t20 = l4;
  t21 = necrosis_bootstrap_rite_37(t20);
  t22 = t21 != UINT64_C(0);
  l5 = t22;
  goto b7;
b6: ;
  l5 = 0;
  goto b7;
b7: ;
  t23 = l5;
  if (t23) goto b8; else goto b9;
b8: ;
  t24 = l3;
  necrosis_bootstrap_rite_103(t24);
  goto b10;
b9: ;
  t25 = l3;
  t26 = l1;
  necrosis_bootstrap_rite_97(t25, t26);
  goto b10;
b10: ;
  t27 = l3;
  t28 = l4;
  t29 = t28 + UINT64_C(32768);
  t30 = necrosis_bootstrap_rite_33(UINT64_C(1), t27, t29);
  t31 = t30 == UINT64_C(0);
  if (t31) goto b11; else goto b12;
b11: ;
  t32 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t33 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t32, (uintptr_t)t33);
  t34 = l1;
  t35 = necrosis_bootstrap_hold(necrosis_rt_display_int(t34));
  necrosis_rt_vec_push_bits(t32, (uintptr_t)t35);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[29]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 28,
      "\072\040\143\157\165\154\144\040\156\157\164\040\162\145\143\157\162\144\040\164\145\155\160\157\162\141\162\171"};
    t36 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t32, (uintptr_t)t36);
  t37 = necrosis_bootstrap_hold(necrosis_rt_format_join(t32));
  necrosis_rt_release(t32);
  necrosis_rt_panic(t37);
b12: ;
  t38 = l2;
  t39 = *t38;
  t40 = t39 - UINT64_C(1);
  t41 = l2;
  *t41 = t40;
  return;
}
static void necrosis_bootstrap_rite_76(uint64_t l0, uint64_t l1, uint64_t * l2) {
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
  uint64_t t12;
  uint64_t * t13;
  uint64_t t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t * t17;
  t0 = l0;
  t1 = l1;
  t2 = necrosis_bootstrap_rite_61(t0, UINT64_C(18446744073709551615), t1);
  l3 = t2;
  t3 = l3;
  t4 = t3 == UINT64_C(0);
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
  t7 = l1;
  t8 = necrosis_bootstrap_hold(necrosis_rt_display_int(t7));
  necrosis_rt_vec_push_bits(t5, (uintptr_t)t8);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[30]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 29,
      "\072\040\145\144\147\145\040\145\156\164\145\162\163\040\164\150\145\040\145\156\164\162\171\040\142\154\157\143\153"};
    t9 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t5, (uintptr_t)t9);
  t10 = necrosis_bootstrap_hold(necrosis_rt_format_join(t5));
  necrosis_rt_release(t5);
  necrosis_rt_panic(t10);
b2: ;
  t11 = l3;
  necrosis_bootstrap_rite_95(t11);
  t12 = l3;
  t13 = l2;
  t14 = *t13;
  t15 = necrosis_bootstrap_signed_value(t12) > necrosis_bootstrap_signed_value(t14);
  if (t15) goto b3; else goto b4;
b3: ;
  t16 = l3;
  t17 = l2;
  *t17 = t16;
  goto b4;
b4: ;
  return;
}
static void necrosis_bootstrap_rite_83(void) {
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
  uint64_t * t19;
  uint64_t t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t t23;
  void * t24;
  void * t25;
  uint64_t t26;
  void * t27;
  void * t28;
  void * t29;
  uint64_t * t30;
  uint64_t t31;
  uint64_t t32;
  uint64_t t33;
  uint64_t * t34;
  uint64_t t35;
  uint64_t t36;
  uint64_t t37;
  uint64_t * t38;
  uint64_t t39;
  uint64_t * t40;
  uint64_t t41;
  uint64_t t42;
  uint64_t t43;
  uint64_t t44;
  uint64_t t45;
  uint64_t t46;
  uint64_t t47;
  uint64_t t48;
  void * t49;
  void * t50;
  uint64_t t51;
  void * t52;
  void * t53;
  void * t54;
  uint64_t * t55;
  uint64_t t56;
  uint64_t t57;
  uint64_t t58;
  uint64_t t59;
  uint64_t t60;
  uint64_t t61;
  uint64_t t62;
  void * t63;
  void * t64;
  uint64_t t65;
  void * t66;
  void * t67;
  void * t68;
  uint64_t t69;
  uint64_t t70;
  uint64_t t71;
  uint64_t t72;
  uint64_t t73;
  uint64_t t74;
  uint64_t t75;
  uint64_t t76;
  uint64_t t77;
  void * t78;
  void * t79;
  uint64_t t80;
  void * t81;
  void * t82;
  void * t83;
  uint64_t * t84;
  uint64_t t85;
  uint64_t t86;
  uint64_t t87;
  uint64_t t88;
  void * t89;
  void * t90;
  uint64_t t91;
  void * t92;
  void * t93;
  void * t94;
  uint64_t * t95;
  uint64_t t96;
  uint64_t t97;
  uint64_t t98;
  uint64_t * t99;
  uint64_t t100;
  uint64_t t101;
  uint64_t t102;
  uint64_t t103;
  uint64_t t104;
  uint64_t t105;
  uint64_t t106;
  uint64_t t107;
  void * t108;
  void * t109;
  uint64_t t110;
  void * t111;
  void * t112;
  void * t113;
  uint64_t * t114;
  uint64_t t115;
  uint64_t t116;
  uint64_t t117;
  void * t118;
  t0 = necrosis_bootstrap_rite_10();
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
  t3 = necrosis_bootstrap_rite_42();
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
  necrosis_bootstrap_rite_80(t6);
  t7 = &l0;
  t8 = necrosis_bootstrap_rite_58(t7);
  l1 = t8;
  goto b5;
b5: ;
  t9 = necrosis_bootstrap_rite_26();
  t10 = t9 != UINT64_C(0);
  if (t10) goto b6; else goto b33;
b6: ;
  t11 = l1;
  t12 = l0;
  t13 = necrosis_bootstrap_rite_63(t11, t12);
  l2 = t13;
  t14 = l0;
  t15 = necrosis_bootstrap_rite_61(UINT64_C(1), UINT64_C(18446744073709551615), t14);
  l3 = t15;
  t16 = necrosis_bootstrap_rite_34(UINT64_C(3));
  l4 = t16;
  t17 = necrosis_bootstrap_rite_27(UINT64_C(5));
  t18 = t17 == UINT64_C(34);
  l5 = t18;
  t19 = &l0;
  t20 = necrosis_bootstrap_rite_59(t19);
  l6 = t20;
  t21 = necrosis_bootstrap_rite_17();
  l7 = t21;
  t22 = necrosis_bootstrap_rite_11();
  t23 = t22 == UINT64_C(0);
  if (t23) goto b7; else goto b8;
b7: ;
  t24 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t25 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t24, (uintptr_t)t25);
  t26 = l0;
  t27 = necrosis_bootstrap_hold(necrosis_rt_display_int(t26));
  necrosis_rt_vec_push_bits(t24, (uintptr_t)t27);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[38]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 37,
      "\072\040\143\157\165\154\144\040\156\157\164\040\163\141\166\145\040\145\170\164\145\162\156\141\154\040\163\171\155\142\157\154"
      "\040\156\141\155\145"};
    t28 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t24, (uintptr_t)t28);
  t29 = necrosis_bootstrap_hold(necrosis_rt_format_join(t24));
  necrosis_rt_release(t24);
  necrosis_rt_panic(t29);
b8: ;
  t30 = &l0;
  t31 = necrosis_bootstrap_rite_59(t30);
  l8 = t31;
  t32 = l0;
  t33 = necrosis_bootstrap_rite_51(UINT64_C(0), t32);
  l9 = t33;
  t34 = &l0;
  t35 = necrosis_bootstrap_rite_59(t34);
  l10 = t35;
  t36 = l0;
  t37 = necrosis_bootstrap_rite_51(UINT64_C(1), t36);
  l11 = t37;
  t38 = &l0;
  t39 = necrosis_bootstrap_rite_59(t38);
  l12 = t39;
  t40 = &l0;
  t41 = necrosis_bootstrap_rite_59(t40);
  l1 = t41;
  t42 = l1;
  t43 = t42 == UINT64_C(9);
  if (t43) goto b9; else goto b12;
b9: ;
  t44 = l3;
  t45 = l2;
  t46 = l4;
  t47 = necrosis_bootstrap_rite_16(t44, t45, t46);
  t48 = t47 == UINT64_C(0);
  if (t48) goto b10; else goto b11;
b10: ;
  t49 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t50 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t49, (uintptr_t)t50);
  t51 = l0;
  t52 = necrosis_bootstrap_hold(necrosis_rt_display_int(t51));
  necrosis_rt_vec_push_bits(t49, (uintptr_t)t52);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[40]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 39,
      "\072\040\151\156\166\141\154\151\144\040\157\162\040\162\145\163\145\162\166\145\144\040\145\170\164\145\162\156\141\154\040\103"
      "\040\163\171\155\142\157\154"};
    t53 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t49, (uintptr_t)t53);
  t54 = necrosis_bootstrap_hold(necrosis_rt_format_join(t49));
  necrosis_rt_release(t49);
  necrosis_rt_panic(t54);
b11: ;
  t55 = &l0;
  t56 = necrosis_bootstrap_rite_59(t55);
  l13 = t56;
  goto b32;
b12: ;
  t57 = l3;
  t58 = l2;
  t59 = l4;
  t60 = l7;
  t61 = necrosis_bootstrap_rite_18(t57, t58, t59, t60);
  t62 = t61 == UINT64_C(0);
  if (t62) goto b13; else goto b14;
b13: ;
  t63 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t64 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t63, (uintptr_t)t64);
  t65 = l0;
  t66 = necrosis_bootstrap_hold(necrosis_rt_display_int(t65));
  necrosis_rt_vec_push_bits(t63, (uintptr_t)t66);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[100]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 99,
      "\072\040\103\040\142\141\143\153\145\156\144\040\162\145\161\165\151\162\145\163\040\163\165\160\160\157\162\164\145\144\040\163"
      "\154\157\164\163\040\141\156\144\040\141\040\163\151\156\147\154\145\040\160\141\162\141\155\145\164\145\162\154\145\163\163\040"
      "\155\141\151\156\040\162\145\164\165\162\156\151\156\147\040\166\157\151\144\054\040\151\156\164\054\040\157\162\040\122\145\163"
      "\165\154\164"};
    t67 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t63, (uintptr_t)t67);
  t68 = necrosis_bootstrap_hold(necrosis_rt_format_join(t63));
  necrosis_rt_release(t63);
  necrosis_rt_panic(t68);
b14: ;
  l14 = UINT64_C(0);
  goto b15;
b15: ;
  t69 = l1;
  t70 = t69 != UINT64_C(7);
  if (t70) goto b16; else goto b26;
b16: ;
  t71 = l14;
  necrosis_bootstrap_rite_19(t71);
  t72 = l14;
  t73 = t72 + UINT64_C(1);
  l14 = t73;
  goto b17;
b17: ;
  t74 = l1;
  t75 = t74 == UINT64_C(8);
  if (t75) goto b18; else goto b21;
b18: ;
  t76 = necrosis_bootstrap_rite_20();
  t77 = t76 == UINT64_C(0);
  if (t77) goto b19; else goto b20;
b19: ;
  t78 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t79 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t78, (uintptr_t)t79);
  t80 = l0;
  t81 = necrosis_bootstrap_hold(necrosis_rt_display_int(t80));
  necrosis_rt_vec_push_bits(t78, (uintptr_t)t81);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[36]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 35,
      "\072\040\165\156\163\165\160\160\157\162\164\145\144\040\103\040\142\141\143\153\145\156\144\040\151\156\163\164\162\165\143\164"
      "\151\157\156"};
    t82 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t78, (uintptr_t)t82);
  t83 = necrosis_bootstrap_hold(necrosis_rt_format_join(t78));
  necrosis_rt_release(t78);
  necrosis_rt_panic(t83);
b20: ;
  t84 = &l0;
  t85 = necrosis_bootstrap_rite_59(t84);
  l1 = t85;
  goto b17;
b21: ;
  t86 = l1;
  t87 = necrosis_bootstrap_rite_21(t86);
  t88 = t87 == UINT64_C(0);
  if (t88) goto b22; else goto b23;
b22: ;
  t89 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t90 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t89, (uintptr_t)t90);
  t91 = l0;
  t92 = necrosis_bootstrap_hold(necrosis_rt_display_int(t91));
  necrosis_rt_vec_push_bits(t89, (uintptr_t)t92);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[35]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 34,
      "\072\040\165\156\163\165\160\160\157\162\164\145\144\040\103\040\142\141\143\153\145\156\144\040\164\145\162\155\151\156\141\164"
      "\157\162"};
    t93 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t89, (uintptr_t)t93);
  t94 = necrosis_bootstrap_hold(necrosis_rt_format_join(t89));
  necrosis_rt_release(t89);
  necrosis_rt_panic(t94);
b23: ;
  t95 = &l0;
  t96 = necrosis_bootstrap_rite_59(t95);
  l1 = t96;
  t97 = l1;
  t98 = t97 == UINT64_C(6);
  if (t98) goto b24; else goto b25;
b24: ;
  t99 = &l0;
  t100 = necrosis_bootstrap_rite_59(t99);
  l1 = t100;
  goto b25;
b25: ;
  goto b15;
b26: ;
  necrosis_bootstrap_rite_22();
  t101 = l5;
  if (t101) goto b27; else goto b28;
b27: ;
  t102 = l3;
  t103 = l2;
  t104 = l4;
  t105 = necrosis_bootstrap_rite_15(t102, t103, t104);
  t106 = t105 == UINT64_C(0);
  l15 = t106;
  goto b29;
b28: ;
  l15 = 0;
  goto b29;
b29: ;
  t107 = l15;
  if (t107) goto b30; else goto b31;
b30: ;
  t108 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t109 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t108, (uintptr_t)t109);
  t110 = l0;
  t111 = necrosis_bootstrap_hold(necrosis_rt_display_int(t110));
  necrosis_rt_vec_push_bits(t108, (uintptr_t)t111);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[26]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 25,
      "\072\040\143\157\165\154\144\040\156\157\164\040\145\155\151\164\040\103\040\145\170\160\157\162\164"};
    t112 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t108, (uintptr_t)t112);
  t113 = necrosis_bootstrap_hold(necrosis_rt_format_join(t108));
  necrosis_rt_release(t108);
  necrosis_rt_panic(t113);
b31: ;
  goto b32;
b32: ;
  t114 = &l0;
  t115 = necrosis_bootstrap_rite_58(t114);
  l1 = t115;
  goto b5;
b33: ;
  t116 = necrosis_bootstrap_rite_23();
  t117 = t116 == UINT64_C(0);
  if (t117) goto b34; else goto b35;
b34: ;
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[54]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 53,
      "\115\111\122\040\103\040\142\141\143\153\145\156\144\072\040\155\151\163\163\151\156\147\040\155\141\151\156\040\157\162\040\143"
      "\157\165\154\144\040\156\157\164\040\167\162\151\164\145\040\157\165\164\160\165\164"};
    t118 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_panic(t118);
b35: ;
  return;
}
static void necrosis_bootstrap_rite_80(uint64_t * l0) {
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
  t1 = necrosis_bootstrap_rite_59(t0);
  t2 = t1 != UINT64_C(1);
  if (t2) goto b2; else goto b1;
b1: ;
  t3 = necrosis_bootstrap_rite_26();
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
  t6 = necrosis_bootstrap_rite_27(UINT64_C(1));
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
static uint64_t necrosis_bootstrap_rite_63(uint64_t l0, uint64_t l1) {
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
  t0 = necrosis_bootstrap_rite_26();
  l2 = t0;
  t1 = l0;
  t2 = t1 != UINT64_C(2);
  if (t2) goto b8; else goto b1;
b1: ;
  t3 = l2;
  t4 = t3 != UINT64_C(5);
  if (t4) goto b2; else goto b6;
b2: ;
  t5 = l2;
  t6 = t5 != UINT64_C(6);
  if (t6) goto b4; else goto b3;
b3: ;
  t7 = necrosis_bootstrap_rite_27(UINT64_C(5));
  t8 = t7 != UINT64_C(34);
  l5 = t8;
  goto b5;
b4: ;
  l5 = 1;
  goto b5;
b5: ;
  t9 = l5;
  l4 = t9;
  goto b7;
b6: ;
  l4 = 0;
  goto b7;
b7: ;
  t10 = l4;
  l3 = t10;
  goto b9;
b8: ;
  l3 = 1;
  goto b9;
b9: ;
  t11 = l3;
  if (t11) goto b10; else goto b11;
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
  t18 = l1;
  t19 = necrosis_bootstrap_rite_61(UINT64_C(1), UINT64_C(18446744073709551615), t18);
  l6 = t19;
  t20 = l1;
  necrosis_bootstrap_rite_62(UINT64_C(4), t20);
  t21 = l1;
  t22 = necrosis_bootstrap_rite_61(UINT64_C(2), UINT64_C(18446744073709551615), t21);
  return t22;
}
static void necrosis_bootstrap_rite_81(void) {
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
  void * t13;
  void * t14;
  uint64_t t15;
  void * t16;
  void * t17;
  void * t18;
  uint64_t t19;
  uint64_t * t20;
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
  uint64_t * t33;
  uint64_t t34;
  uint64_t t35;
  uint64_t t36;
  uint64_t t37;
  uint64_t t38;
  uint64_t t39;
  uint64_t * t40;
  uint64_t t41;
  uint64_t * t42;
  uint64_t t43;
  uint64_t t44;
  uint64_t t45;
  void * t46;
  void * t47;
  uint64_t t48;
  void * t49;
  void * t50;
  void * t51;
  uint64_t t52;
  uint64_t t53;
  uint64_t t54;
  void * t55;
  void * t56;
  uint64_t t57;
  void * t58;
  void * t59;
  uint64_t t60;
  void * t61;
  void * t62;
  uint64_t t63;
  uint64_t t64;
  void * t65;
  l0 = UINT64_C(0);
  t0 = &l0;
  necrosis_bootstrap_rite_80(t0);
  t1 = &l0;
  t2 = necrosis_bootstrap_rite_58(t1);
  l1 = t2;
  goto b1;
b1: ;
  t3 = necrosis_bootstrap_rite_26();
  t4 = t3 != UINT64_C(0);
  if (t4) goto b2; else goto b13;
b2: ;
  t5 = l1;
  t6 = l0;
  t7 = necrosis_bootstrap_rite_63(t5, t6);
  l2 = t7;
  t8 = l0;
  t9 = necrosis_bootstrap_rite_61(UINT64_C(1), UINT64_C(18446744073709551615), t8);
  l3 = t9;
  t10 = necrosis_bootstrap_rite_34(UINT64_C(3));
  l4 = t10;
  t11 = l4;
  t12 = t11 == UINT64_C(0);
  if (t12) goto b3; else goto b4;
b3: ;
  t13 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t14 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t13, (uintptr_t)t14);
  t15 = l0;
  t16 = necrosis_bootstrap_hold(necrosis_rt_display_int(t15));
  necrosis_rt_vec_push_bits(t13, (uintptr_t)t16);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[24]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 23,
      "\072\040\151\156\166\141\154\151\144\040\162\145\164\165\162\156\040\164\151\163\163\165\145"};
    t17 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t13, (uintptr_t)t17);
  t18 = necrosis_bootstrap_hold(necrosis_rt_format_join(t13));
  necrosis_rt_release(t13);
  necrosis_rt_panic(t18);
b4: ;
  t19 = l2;
  t20 = &l0;
  t21 = necrosis_bootstrap_rite_78(t19, t20, 1);
  l5 = t21;
  t22 = l3;
  t23 = l2;
  t24 = l4;
  t25 = necrosis_bootstrap_rite_44(t22, t23, t24);
  t26 = t25 == UINT64_C(0);
  if (t26) goto b5; else goto b6;
b5: ;
  t27 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t28 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t27, (uintptr_t)t28);
  t29 = l0;
  t30 = necrosis_bootstrap_hold(necrosis_rt_display_int(t29));
  necrosis_rt_vec_push_bits(t27, (uintptr_t)t30);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[33]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 32,
      "\072\040\143\157\165\154\144\040\156\157\164\040\163\164\157\162\145\040\162\151\164\145\040\163\151\147\156\141\164\165\162\145"};
    t31 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t27, (uintptr_t)t31);
  t32 = necrosis_bootstrap_hold(necrosis_rt_format_join(t27));
  necrosis_rt_release(t27);
  necrosis_rt_panic(t32);
b6: ;
  t33 = &l0;
  t34 = necrosis_bootstrap_rite_59(t33);
  l1 = t34;
  goto b7;
b7: ;
  t35 = l1;
  t36 = t35 != UINT64_C(7);
  if (t36) goto b9; else goto b8;
b8: ;
  t37 = necrosis_bootstrap_rite_26();
  t38 = t37 != UINT64_C(1);
  l6 = t38;
  goto b10;
b9: ;
  l6 = 1;
  goto b10;
b10: ;
  t39 = l6;
  if (t39) goto b11; else goto b12;
b11: ;
  t40 = &l0;
  t41 = necrosis_bootstrap_rite_59(t40);
  l1 = t41;
  goto b7;
b12: ;
  t42 = &l0;
  t43 = necrosis_bootstrap_rite_58(t42);
  l1 = t43;
  goto b1;
b13: ;
  t44 = necrosis_bootstrap_rite_14();
  t45 = t44 == UINT64_C(0);
  if (t45) goto b14; else goto b15;
b14: ;
  t46 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t47 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t46, (uintptr_t)t47);
  t48 = l0;
  t49 = necrosis_bootstrap_hold(necrosis_rt_display_int(t48));
  necrosis_rt_vec_push_bits(t46, (uintptr_t)t49);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[26]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 25,
      "\072\040\144\165\160\154\151\143\141\164\145\040\103\040\145\170\160\157\162\164\040\156\141\155\145"};
    t50 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t46, (uintptr_t)t50);
  t51 = necrosis_bootstrap_hold(necrosis_rt_format_join(t46));
  necrosis_rt_release(t46);
  necrosis_rt_panic(t51);
b15: ;
  t52 = necrosis_bootstrap_rite_45();
  l7 = t52;
  t53 = l7;
  t54 = necrosis_bootstrap_signed_value(t53) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t54) goto b16; else goto b17;
b16: ;
  t55 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t56 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t55, (uintptr_t)t56);
  t57 = l0;
  t58 = necrosis_bootstrap_hold(necrosis_rt_display_int(t57));
  necrosis_rt_vec_push_bits(t55, (uintptr_t)t58);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[25]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 24,
      "\072\040\144\165\160\154\151\143\141\164\145\040\162\151\164\145\040\163\171\155\142\157\154\040"};
    t59 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t55, (uintptr_t)t59);
  t60 = l7;
  t61 = necrosis_bootstrap_hold(necrosis_rt_display_int(t60));
  necrosis_rt_vec_push_bits(t55, (uintptr_t)t61);
  t62 = necrosis_bootstrap_hold(necrosis_rt_format_join(t55));
  necrosis_rt_release(t55);
  necrosis_rt_panic(t62);
b17: ;
  t63 = necrosis_bootstrap_rite_0();
  t64 = t63 == UINT64_C(0);
  if (t64) goto b18; else goto b19;
b18: ;
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[41]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 40,
      "\115\111\122\072\040\143\157\165\154\144\040\156\157\164\040\141\154\154\157\143\141\164\145\040\142\157\162\162\157\167\040\163"
      "\165\155\155\141\162\151\145\163"};
    t65 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_panic(t65);
b19: ;
  return;
}
static void necrosis_bootstrap_rite_75(uint64_t l0, uint64_t * l1, uint64_t l2) {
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
  void * t30;
  void * t31;
  uint64_t t32;
  void * t33;
  void * t34;
  void * t35;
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
  void * t107;
  void * t108;
  uint64_t t109;
  void * t110;
  void * t111;
  void * t112;
  uint64_t t113;
  uint64_t t114;
  uint64_t * t115;
  uint64_t t116;
  uint64_t t117;
  uint64_t t118;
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
  void * t137;
  void * t138;
  uint64_t t139;
  void * t140;
  void * t141;
  void * t142;
  uint64_t t143;
  uint64_t * t144;
  uint64_t t145;
  uint64_t t146;
  uint64_t t147;
  uint64_t t148;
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
  void * t167;
  void * t168;
  uint64_t t169;
  void * t170;
  void * t171;
  void * t172;
  uint64_t t173;
  uint64_t t174;
  uint64_t * t175;
  uint64_t t176;
  uint64_t t177;
  uint64_t t178;
  uint64_t t179;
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
  uint64_t * t191;
  uint64_t t192;
  uint64_t t193;
  uint64_t t194;
  uint64_t t195;
  uint64_t t196;
  uint64_t t197;
  uint64_t t198;
  uint64_t t199;
  uint64_t t200;
  uint64_t t201;
  uint64_t t202;
  uint64_t t203;
  void * t204;
  void * t205;
  uint64_t t206;
  void * t207;
  void * t208;
  void * t209;
  uint64_t t210;
  uint64_t t211;
  uint64_t * t212;
  uint64_t t213;
  uint64_t t214;
  uint64_t t215;
  uint64_t t216;
  uint64_t t217;
  uint64_t t218;
  uint64_t t219;
  uint64_t t220;
  uint64_t t221;
  uint64_t t222;
  uint64_t t223;
  uint64_t t224;
  uint64_t t225;
  uint64_t t226;
  uint64_t t227;
  uint64_t t228;
  void * t229;
  void * t230;
  uint64_t t231;
  void * t232;
  void * t233;
  void * t234;
  uint64_t t235;
  uint64_t t236;
  uint64_t * t237;
  uint64_t t238;
  uint64_t t239;
  uint64_t t240;
  uint64_t t241;
  uint64_t t242;
  uint64_t t243;
  uint64_t t244;
  uint64_t t245;
  uint64_t t246;
  uint64_t t247;
  uint64_t t248;
  uint64_t t249;
  uint64_t t250;
  uint64_t t251;
  uint64_t t252;
  uint64_t t253;
  uint64_t * t254;
  uint64_t t255;
  uint64_t t256;
  uint64_t t257;
  uint64_t t258;
  uint64_t t259;
  uint64_t t260;
  uint64_t t261;
  uint64_t t262;
  uint64_t * t263;
  uint64_t t264;
  uint64_t t265;
  uint64_t t266;
  uint64_t t267;
  uint64_t t268;
  uint64_t t269;
  uint64_t t270;
  uint64_t t271;
  uint64_t t272;
  uint64_t t273;
  uint64_t t274;
  uint64_t t275;
  uint64_t * t276;
  uint64_t t277;
  uint64_t t278;
  uint64_t t279;
  uint64_t t280;
  uint64_t t281;
  uint64_t t282;
  uint64_t t283;
  uint64_t t284;
  uint64_t t285;
  uint64_t t286;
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
  void * t315;
  void * t316;
  uint64_t t317;
  void * t318;
  void * t319;
  void * t320;
  uint64_t t321;
  uint64_t t322;
  uint64_t t323;
  uint64_t t324;
  uint64_t * t325;
  uint64_t t326;
  uint64_t t327;
  uint64_t t328;
  uint64_t t329;
  uint64_t t330;
  uint64_t t331;
  uint64_t t332;
  uint64_t t333;
  void * t334;
  void * t335;
  uint64_t t336;
  void * t337;
  void * t338;
  void * t339;
  void * t340;
  void * t341;
  uint64_t t342;
  void * t343;
  void * t344;
  void * t345;
  t0 = necrosis_bootstrap_rite_26();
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
  necrosis_bootstrap_rite_62(UINT64_C(1), t9);
  t10 = necrosis_bootstrap_rite_27(UINT64_C(2));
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
  t17 = necrosis_bootstrap_rite_72(UINT64_C(3), t16, 0);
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
  if (t22) goto b11; else goto b14;
b11: ;
  t23 = l0;
  t24 = necrosis_bootstrap_rite_61(UINT64_C(3), UINT64_C(18446744073709551615), t23);
  l8 = t24;
  t25 = l8;
  t26 = l0;
  t27 = necrosis_bootstrap_rite_52(UINT64_C(0), t25, t26);
  t28 = necrosis_bootstrap_rite_38(t27);
  t29 = t28 == UINT64_C(0);
  if (t29) goto b12; else goto b13;
b12: ;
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
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[35]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 34,
      "\072\040\162\145\154\145\141\163\145\040\162\145\161\165\151\162\145\163\040\141\040\143\157\165\156\164\145\144\040\154\157\143"
      "\141\154"};
    t34 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t30, (uintptr_t)t34);
  t35 = necrosis_bootstrap_hold(necrosis_rt_format_join(t30));
  necrosis_rt_release(t30);
  necrosis_rt_panic(t35);
b13: ;
  t36 = l8;
  necrosis_bootstrap_rite_101(t36);
  return;
b14: ;
  t37 = l4;
  t38 = t37 == UINT64_C(23);
  if (t38) goto b15; else goto b16;
b15: ;
  t39 = l3;
  t40 = t39 == UINT64_C(5);
  l9 = t40;
  goto b17;
b16: ;
  l9 = 0;
  goto b17;
b17: ;
  t41 = l9;
  if (t41) goto b18; else goto b35;
b18: ;
  t42 = l0;
  t43 = necrosis_bootstrap_rite_61(UINT64_C(3), UINT64_C(18446744073709551615), t42);
  l10 = t43;
  t44 = l0;
  t45 = necrosis_bootstrap_rite_53(UINT64_C(4), t44);
  l11 = t45;
  t46 = l11;
  t47 = l10;
  t48 = l0;
  t49 = necrosis_bootstrap_rite_52(UINT64_C(0), t47, t48);
  t50 = l0;
  necrosis_bootstrap_rite_54(t46, t49, t50);
  t51 = l11;
  t52 = necrosis_bootstrap_signed_value(t51) > necrosis_bootstrap_signed_value(UINT64_C(6));
  if (t52) goto b19; else goto b20;
b19: ;
  t53 = l11;
  t54 = necrosis_bootstrap_rite_37(t53);
  t55 = t54 != UINT64_C(0);
  l12 = t55;
  goto b21;
b20: ;
  l12 = 0;
  goto b21;
b21: ;
  t56 = l12;
  if (t56) goto b22; else goto b23;
b22: ;
  t57 = l0;
  necrosis_bootstrap_rite_64(UINT64_C(4), t57, 0);
  goto b23;
b23: ;
  t58 = l11;
  t59 = t58 == UINT64_C(8);
  if (t59) goto b31; else goto b24;
b24: ;
  t60 = l2;
  if (t60) goto b25; else goto b26;
b25: ;
  t61 = l11;
  t62 = necrosis_bootstrap_signed_value(t61) > necrosis_bootstrap_signed_value(UINT64_C(6));
  l14 = t62;
  goto b27;
b26: ;
  l14 = 0;
  goto b27;
b27: ;
  t63 = l14;
  if (t63) goto b28; else goto b29;
b28: ;
  t64 = l11;
  t65 = necrosis_bootstrap_rite_35(t64);
  t66 = t65 != UINT64_C(0);
  l15 = t66;
  goto b30;
b29: ;
  l15 = 0;
  goto b30;
b30: ;
  t67 = l15;
  l13 = t67;
  goto b32;
b31: ;
  l13 = 1;
  goto b32;
b32: ;
  t68 = l13;
  if (t68) goto b33; else goto b34;
b33: ;
  t69 = l10;
  t70 = l0;
  t71 = necrosis_bootstrap_rite_74(UINT64_C(4), t70);
  necrosis_bootstrap_rite_119(t69, t71, 1);
  goto b34;
b34: ;
  t72 = l10;
  necrosis_bootstrap_rite_100(t72);
  return;
b35: ;
  t73 = l4;
  t74 = t73 == UINT64_C(29);
  if (t74) goto b36; else goto b37;
b36: ;
  t75 = l3;
  t76 = t75 == UINT64_C(5);
  l16 = t76;
  goto b38;
b37: ;
  l16 = 0;
  goto b38;
b38: ;
  t77 = l16;
  if (t77) goto b39; else goto b45;
b39: ;
  t78 = l0;
  t79 = necrosis_bootstrap_rite_53(UINT64_C(4), t78);
  l17 = t79;
  t80 = l17;
  t81 = l0;
  t82 = necrosis_bootstrap_rite_73(UINT64_C(3), t81);
  t83 = l0;
  necrosis_bootstrap_rite_54(t80, t82, t83);
  t84 = l17;
  t85 = necrosis_bootstrap_signed_value(t84) > necrosis_bootstrap_signed_value(UINT64_C(6));
  if (t85) goto b40; else goto b41;
b40: ;
  t86 = l17;
  t87 = necrosis_bootstrap_rite_37(t86);
  t88 = t87 != UINT64_C(0);
  l18 = t88;
  goto b42;
b41: ;
  l18 = 0;
  goto b42;
b42: ;
  t89 = l18;
  if (t89) goto b43; else goto b44;
b43: ;
  t90 = l0;
  necrosis_bootstrap_rite_64(UINT64_C(4), t90, 0);
  goto b44;
b44: ;
  return;
b45: ;
  t91 = l4;
  t92 = t91 == UINT64_C(22);
  if (t92) goto b46; else goto b47;
b46: ;
  t93 = l3;
  t94 = t93 == UINT64_C(5);
  l19 = t94;
  goto b48;
b47: ;
  l19 = 0;
  goto b48;
b48: ;
  t95 = l19;
  if (t95) goto b49; else goto b66;
b49: ;
  t96 = l0;
  t97 = necrosis_bootstrap_rite_61(UINT64_C(4), UINT64_C(18446744073709551615), t96);
  l20 = t97;
  t98 = l20;
  t99 = l0;
  t100 = necrosis_bootstrap_rite_70(t98, t99);
  l21 = t100;
  t101 = l21;
  t102 = necrosis_bootstrap_signed_value(t101) > necrosis_bootstrap_signed_value(UINT64_C(6));
  if (t102) goto b50; else goto b51;
b50: ;
  t103 = l21;
  t104 = necrosis_bootstrap_rite_37(t103);
  t105 = t104 != UINT64_C(0);
  l22 = t105;
  goto b52;
b51: ;
  l22 = 0;
  goto b52;
b52: ;
  t106 = l22;
  if (t106) goto b53; else goto b54;
b53: ;
  t107 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t108 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t107, (uintptr_t)t108);
  t109 = l0;
  t110 = necrosis_bootstrap_hold(necrosis_rt_display_int(t109));
  necrosis_rt_vec_push_bits(t107, (uintptr_t)t110);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[48]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 47,
      "\072\040\157\167\156\145\144\040\154\157\143\141\154\163\040\162\145\161\165\151\162\145\040\164\141\153\145\137\157\167\156\145"
      "\144\040\157\162\040\162\145\141\144\137\157\167\156\145\144"};
    t111 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t107, (uintptr_t)t111);
  t112 = necrosis_bootstrap_hold(necrosis_rt_format_join(t107));
  necrosis_rt_release(t107);
  necrosis_rt_panic(t112);
b54: ;
  t113 = l21;
  t114 = l0;
  t115 = l1;
  necrosis_bootstrap_rite_55(t113, t114, t115);
  t116 = l21;
  t117 = t116 == UINT64_C(8);
  if (t117) goto b62; else goto b55;
b55: ;
  t118 = l2;
  if (t118) goto b56; else goto b57;
b56: ;
  t119 = l21;
  t120 = necrosis_bootstrap_signed_value(t119) > necrosis_bootstrap_signed_value(UINT64_C(6));
  l24 = t120;
  goto b58;
b57: ;
  l24 = 0;
  goto b58;
b58: ;
  t121 = l24;
  if (t121) goto b59; else goto b60;
b59: ;
  t122 = l21;
  t123 = necrosis_bootstrap_rite_35(t122);
  t124 = t123 != UINT64_C(0);
  l25 = t124;
  goto b61;
b60: ;
  l25 = 0;
  goto b61;
b61: ;
  t125 = l25;
  l23 = t125;
  goto b63;
b62: ;
  l23 = 1;
  goto b63;
b63: ;
  t126 = l23;
  if (t126) goto b64; else goto b65;
b64: ;
  t127 = l20;
  t128 = l0;
  t129 = necrosis_bootstrap_rite_61(UINT64_C(3), UINT64_C(18446744073709551615), t128);
  necrosis_bootstrap_rite_119(t127, t129, 0);
  goto b65;
b65: ;
  return;
b66: ;
  t130 = l4;
  t131 = t130 == UINT64_C(24);
  if (t131) goto b67; else goto b68;
b67: ;
  t132 = l3;
  t133 = t132 == UINT64_C(5);
  l26 = t133;
  goto b69;
b68: ;
  l26 = 0;
  goto b69;
b69: ;
  t134 = l26;
  if (t134) goto b70; else goto b73;
b70: ;
  t135 = necrosis_bootstrap_rite_6();
  t136 = t135 == UINT64_C(0);
  if (t136) goto b71; else goto b72;
b71: ;
  t137 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t138 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t137, (uintptr_t)t138);
  t139 = l0;
  t140 = necrosis_bootstrap_hold(necrosis_rt_display_int(t139));
  necrosis_rt_vec_push_bits(t137, (uintptr_t)t140);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[40]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 39,
      "\072\040\151\156\166\141\154\151\144\040\125\124\106\055\070\040\163\164\162\151\156\147\040\154\151\164\145\162\141\154\040\145"
      "\156\143\157\144\151\156\147"};
    t141 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t137, (uintptr_t)t141);
  t142 = necrosis_bootstrap_hold(necrosis_rt_format_join(t137));
  necrosis_rt_release(t137);
  necrosis_rt_panic(t142);
b72: ;
  t143 = l0;
  t144 = l1;
  necrosis_bootstrap_rite_55(UINT64_C(6), t143, t144);
  return;
b73: ;
  t145 = l4;
  t146 = t145 == UINT64_C(25);
  if (t146) goto b75; else goto b74;
b74: ;
  t147 = l4;
  t148 = t147 == UINT64_C(26);
  l27 = t148;
  goto b76;
b75: ;
  l27 = 1;
  goto b76;
b76: ;
  t149 = l27;
  if (t149) goto b77; else goto b78;
b77: ;
  t150 = l3;
  t151 = t150 == UINT64_C(5);
  l28 = t151;
  goto b79;
b78: ;
  l28 = 0;
  goto b79;
b79: ;
  t152 = l28;
  if (t152) goto b80; else goto b92;
b80: ;
  t153 = l0;
  t154 = necrosis_bootstrap_rite_53(UINT64_C(4), t153);
  l29 = t154;
  t155 = l4;
  t156 = t155 == UINT64_C(25);
  if (t156) goto b81; else goto b82;
b81: ;
  t157 = l29;
  t158 = necrosis_bootstrap_rite_56(t157);
  t159 = !t158;
  l30 = t159;
  goto b83;
b82: ;
  l30 = 0;
  goto b83;
b83: ;
  t160 = l30;
  if (t160) goto b88; else goto b84;
b84: ;
  t161 = l4;
  t162 = t161 == UINT64_C(26);
  if (t162) goto b85; else goto b86;
b85: ;
  t163 = l29;
  t164 = t163 != UINT64_C(3);
  l32 = t164;
  goto b87;
b86: ;
  l32 = 0;
  goto b87;
b87: ;
  t165 = l32;
  l31 = t165;
  goto b89;
b88: ;
  l31 = 1;
  goto b89;
b89: ;
  t166 = l31;
  if (t166) goto b90; else goto b91;
b90: ;
  t167 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t168 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t167, (uintptr_t)t168);
  t169 = l0;
  t170 = necrosis_bootstrap_hold(necrosis_rt_display_int(t169));
  necrosis_rt_vec_push_bits(t167, (uintptr_t)t170);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[31]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 30,
      "\072\040\151\156\166\141\154\151\144\040\165\156\141\162\171\040\157\160\145\162\141\156\144\040\164\151\163\163\165\145"};
    t171 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t167, (uintptr_t)t171);
  t172 = necrosis_bootstrap_hold(necrosis_rt_format_join(t167));
  necrosis_rt_release(t167);
  necrosis_rt_panic(t172);
b91: ;
  t173 = l29;
  t174 = l0;
  t175 = l1;
  necrosis_bootstrap_rite_55(t173, t174, t175);
  return;
b92: ;
  t176 = l4;
  t177 = t176 == UINT64_C(17);
  if (t177) goto b94; else goto b93;
b93: ;
  t178 = l4;
  t179 = t178 == UINT64_C(27);
  l33 = t179;
  goto b95;
b94: ;
  l33 = 1;
  goto b95;
b95: ;
  t180 = l33;
  if (t180) goto b97; else goto b96;
b96: ;
  t181 = l4;
  t182 = t181 == UINT64_C(28);
  l34 = t182;
  goto b98;
b97: ;
  l34 = 1;
  goto b98;
b98: ;
  t183 = l34;
  if (t183) goto b99; else goto b100;
b99: ;
  t184 = l3;
  t185 = t184 == UINT64_C(6);
  l35 = t185;
  goto b101;
b100: ;
  l35 = 0;
  goto b101;
b101: ;
  t186 = l35;
  if (t186) goto b102; else goto b103;
b102: ;
  t187 = l4;
  t188 = l0;
  t189 = necrosis_bootstrap_rite_57(t187, t188);
  t190 = l0;
  t191 = l1;
  necrosis_bootstrap_rite_55(t189, t190, t191);
  return;
b103: ;
  t192 = l4;
  t193 = t192 == UINT64_C(16);
  if (t193) goto b104; else goto b105;
b104: ;
  t194 = l3;
  t195 = t194 == UINT64_C(5);
  l36 = t195;
  goto b106;
b105: ;
  l36 = 0;
  goto b106;
b106: ;
  t196 = l36;
  if (t196) goto b107; else goto b112;
b107: ;
  t197 = l0;
  t198 = necrosis_bootstrap_rite_61(UINT64_C(4), UINT64_C(18446744073709551615), t197);
  t199 = l0;
  t200 = necrosis_bootstrap_rite_70(t198, t199);
  t201 = necrosis_bootstrap_rite_36(t200);
  l37 = t201;
  t202 = l37;
  t203 = t202 == UINT64_C(0);
  if (t203) goto b108; else goto b109;
b108: ;
  t204 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t205 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t204, (uintptr_t)t205);
  t206 = l0;
  t207 = necrosis_bootstrap_hold(necrosis_rt_display_int(t206));
  necrosis_rt_vec_push_bits(t204, (uintptr_t)t207);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[42]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 41,
      "\072\040\154\157\143\141\154\040\164\151\163\163\165\145\040\143\141\156\156\157\164\040\142\145\040\155\165\164\141\142\154\171"
      "\040\142\157\162\162\157\167\145\144"};
    t208 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t204, (uintptr_t)t208);
  t209 = necrosis_bootstrap_hold(necrosis_rt_format_join(t204));
  necrosis_rt_release(t204);
  necrosis_rt_panic(t209);
b109: ;
  t210 = l37;
  t211 = l0;
  t212 = l1;
  necrosis_bootstrap_rite_55(t210, t211, t212);
  t213 = l2;
  if (t213) goto b110; else goto b111;
b110: ;
  t214 = l0;
  t215 = necrosis_bootstrap_rite_61(UINT64_C(3), UINT64_C(18446744073709551615), t214);
  necrosis_bootstrap_rite_116(t215);
  goto b111;
b111: ;
  return;
b112: ;
  t216 = l4;
  t217 = t216 == UINT64_C(31);
  if (t217) goto b113; else goto b114;
b113: ;
  t218 = l3;
  t219 = t218 == UINT64_C(5);
  l38 = t219;
  goto b115;
b114: ;
  l38 = 0;
  goto b115;
b115: ;
  t220 = l38;
  if (t220) goto b116; else goto b122;
b116: ;
  t221 = l0;
  t222 = necrosis_bootstrap_rite_73(UINT64_C(4), t221);
  l39 = t222;
  t223 = l39;
  t224 = necrosis_bootstrap_signed_value(t223) > necrosis_bootstrap_signed_value(UINT64_C(6));
  if (t224) goto b117; else goto b118;
b117: ;
  t225 = l39;
  t226 = necrosis_bootstrap_rite_37(t225);
  t227 = t226 != UINT64_C(0);
  l40 = t227;
  goto b119;
b118: ;
  l40 = 0;
  goto b119;
b119: ;
  t228 = l40;
  if (t228) goto b120; else goto b121;
b120: ;
  t229 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t230 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t229, (uintptr_t)t230);
  t231 = l0;
  t232 = necrosis_bootstrap_hold(necrosis_rt_display_int(t231));
  necrosis_rt_vec_push_bits(t229, (uintptr_t)t232);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[41]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 40,
      "\072\040\141\040\162\145\146\145\162\145\156\143\145\144\040\157\167\156\145\162\040\162\145\161\165\151\162\145\163\040\162\145"
      "\141\144\137\157\167\156\145\144"};
    t233 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t229, (uintptr_t)t233);
  t234 = necrosis_bootstrap_hold(necrosis_rt_format_join(t229));
  necrosis_rt_release(t229);
  necrosis_rt_panic(t234);
b121: ;
  t235 = l39;
  t236 = l0;
  t237 = l1;
  necrosis_bootstrap_rite_55(t235, t236, t237);
  return;
b122: ;
  t238 = l4;
  t239 = t238 == UINT64_C(32);
  if (t239) goto b123; else goto b124;
b123: ;
  t240 = l3;
  t241 = t240 == UINT64_C(5);
  l41 = t241;
  goto b125;
b124: ;
  l41 = 0;
  goto b125;
b125: ;
  t242 = l41;
  if (t242) goto b126; else goto b127;
b126: ;
  t243 = l0;
  t244 = necrosis_bootstrap_rite_61(UINT64_C(4), UINT64_C(18446744073709551615), t243);
  l42 = t244;
  t245 = l42;
  t246 = l0;
  t247 = necrosis_bootstrap_rite_70(t245, t246);
  l43 = t247;
  t248 = l43;
  t249 = l0;
  t250 = necrosis_bootstrap_rite_71(t248, t249);
  l44 = t250;
  t251 = l42;
  necrosis_bootstrap_rite_101(t251);
  t252 = l43;
  t253 = l0;
  t254 = l1;
  necrosis_bootstrap_rite_55(t252, t253, t254);
  return;
b127: ;
  t255 = l4;
  t256 = t255 == UINT64_C(33);
  if (t256) goto b128; else goto b129;
b128: ;
  t257 = l3;
  t258 = t257 == UINT64_C(5);
  l45 = t258;
  goto b130;
b129: ;
  l45 = 0;
  goto b130;
b130: ;
  t259 = l45;
  if (t259) goto b131; else goto b132;
b131: ;
  t260 = l0;
  t261 = necrosis_bootstrap_rite_72(UINT64_C(4), t260, 1);
  t262 = l0;
  t263 = l1;
  necrosis_bootstrap_rite_55(t261, t262, t263);
  return;
b132: ;
  t264 = l4;
  t265 = t264 == UINT64_C(19);
  if (t265) goto b133; else goto b134;
b133: ;
  t266 = l3;
  t267 = necrosis_bootstrap_signed_value(t266) >= necrosis_bootstrap_signed_value(UINT64_C(5));
  l46 = t267;
  goto b135;
b134: ;
  l46 = 0;
  goto b135;
b135: ;
  t268 = l46;
  if (t268) goto b136; else goto b139;
b136: ;
  t269 = l0;
  t270 = l2;
  t271 = necrosis_bootstrap_rite_69(t269, t270);
  l47 = t271;
  t272 = necrosis_bootstrap_rite_27(UINT64_C(3));
  t273 = t272 != UINT64_C(30);
  if (t273) goto b137; else goto b138;
b137: ;
  t274 = l47;
  t275 = l0;
  t276 = l1;
  necrosis_bootstrap_rite_55(t274, t275, t276);
  goto b138;
b138: ;
  return;
b139: ;
  t277 = l4;
  t278 = t277 == UINT64_C(18);
  if (t278) goto b140; else goto b144;
b140: ;
  t279 = l3;
  t280 = t279 == UINT64_C(7);
  if (t280) goto b142; else goto b141;
b141: ;
  t281 = l3;
  t282 = t281 == UINT64_C(8);
  l49 = t282;
  goto b143;
b142: ;
  l49 = 1;
  goto b143;
b143: ;
  t283 = l49;
  l48 = t283;
  goto b145;
b144: ;
  l48 = 0;
  goto b145;
b145: ;
  t284 = l48;
  if (t284) goto b153; else goto b146;
b146: ;
  t285 = l4;
  t286 = t285 == UINT64_C(20);
  if (t286) goto b147; else goto b148;
b147: ;
  t287 = l3;
  t288 = necrosis_bootstrap_signed_value(t287) >= necrosis_bootstrap_signed_value(UINT64_C(6));
  l51 = t288;
  goto b149;
b148: ;
  l51 = 0;
  goto b149;
b149: ;
  t289 = l51;
  if (t289) goto b150; else goto b151;
b150: ;
  t290 = l3;
  t291 = necrosis_bootstrap_signed_value(t290) <= necrosis_bootstrap_signed_value(UINT64_C(8));
  l52 = t291;
  goto b152;
b151: ;
  l52 = 0;
  goto b152;
b152: ;
  t292 = l52;
  l50 = t292;
  goto b154;
b153: ;
  l50 = 1;
  goto b154;
b154: ;
  t293 = l50;
  if (t293) goto b155; else goto b165;
b155: ;
  t294 = l0;
  t295 = necrosis_bootstrap_rite_72(UINT64_C(4), t294, 1);
  l53 = t295;
  t296 = l0;
  t297 = necrosis_bootstrap_rite_66(t296);
  l54 = t297;
  l55 = UINT64_C(1);
  l56 = UINT64_C(1);
  t298 = l4;
  t299 = t298 == UINT64_C(18);
  if (t299) goto b156; else goto b159;
b156: ;
  l55 = UINT64_C(2);
  t300 = necrosis_bootstrap_rite_27(UINT64_C(6));
  t301 = t300 != UINT64_C(30);
  if (t301) goto b157; else goto b158;
b157: ;
  t302 = l0;
  t303 = necrosis_bootstrap_rite_53(UINT64_C(6), t302);
  l56 = t303;
  goto b158;
b158: ;
  goto b160;
b159: ;
  t304 = l0;
  t305 = necrosis_bootstrap_rite_67(UINT64_C(6), t304);
  l56 = t305;
  goto b160;
b160: ;
  t306 = l0;
  t307 = necrosis_bootstrap_rite_67(UINT64_C(7), t306);
  l57 = t307;
  t308 = l55;
  t309 = l54;
  t310 = l53;
  t311 = l56;
  t312 = l57;
  t313 = necrosis_bootstrap_rite_47(t308, UINT64_C(5), t309, t310, t311, t312);
  t314 = t313 == UINT64_C(0);
  if (t314) goto b161; else goto b162;
b161: ;
  t315 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t316 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t315, (uintptr_t)t316);
  t317 = l0;
  t318 = necrosis_bootstrap_hold(necrosis_rt_display_int(t317));
  necrosis_rt_vec_push_bits(t315, (uintptr_t)t318);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[36]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 35,
      "\072\040\151\156\166\141\154\151\144\040\157\167\156\145\144\040\157\160\145\162\141\164\151\157\156\040\163\151\147\156\141\164"
      "\165\162\145"};
    t319 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t315, (uintptr_t)t319);
  t320 = necrosis_bootstrap_hold(necrosis_rt_format_join(t315));
  necrosis_rt_release(t315);
  necrosis_rt_panic(t320);
b162: ;
  t321 = l54;
  t322 = t321 != UINT64_C(1);
  if (t322) goto b163; else goto b164;
b163: ;
  t323 = l54;
  t324 = l0;
  t325 = l1;
  necrosis_bootstrap_rite_55(t323, t324, t325);
  goto b164;
b164: ;
  return;
b165: ;
  t326 = l4;
  t327 = necrosis_bootstrap_signed_value(t326) < necrosis_bootstrap_signed_value(UINT64_C(15));
  if (t327) goto b167; else goto b166;
b166: ;
  t328 = l4;
  t329 = t328 == UINT64_C(21);
  l58 = t329;
  goto b168;
b167: ;
  l58 = 1;
  goto b168;
b168: ;
  t330 = l58;
  if (t330) goto b170; else goto b169;
b169: ;
  t331 = l4;
  t332 = t331 == UINT64_C(30);
  l59 = t332;
  goto b171;
b170: ;
  l59 = 1;
  goto b171;
b171: ;
  t333 = l59;
  if (t333) goto b172; else goto b173;
b172: ;
  t334 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t335 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t334, (uintptr_t)t335);
  t336 = l0;
  t337 = necrosis_bootstrap_hold(necrosis_rt_display_int(t336));
  necrosis_rt_vec_push_bits(t334, (uintptr_t)t337);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[22]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 21,
      "\072\040\165\156\153\156\157\167\156\040\151\156\163\164\162\165\143\164\151\157\156"};
    t338 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t334, (uintptr_t)t338);
  t339 = necrosis_bootstrap_hold(necrosis_rt_format_join(t334));
  necrosis_rt_release(t334);
  necrosis_rt_panic(t339);
b173: ;
  t340 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t341 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t340, (uintptr_t)t341);
  t342 = l0;
  t343 = necrosis_bootstrap_hold(necrosis_rt_display_int(t342));
  necrosis_rt_vec_push_bits(t340, (uintptr_t)t343);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[26]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 25,
      "\072\040\167\162\157\156\147\040\151\156\163\164\162\165\143\164\151\157\156\040\141\162\151\164\171"};
    t344 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t340, (uintptr_t)t344);
  t345 = necrosis_bootstrap_hold(necrosis_rt_format_join(t340));
  necrosis_rt_release(t340);
  necrosis_rt_panic(t345);
}
static uint64_t necrosis_bootstrap_rite_60(uint64_t l0, uint64_t l1, uint64_t l2) {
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
  t2 = necrosis_bootstrap_rite_29(t0, t1);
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
  t10 = necrosis_bootstrap_rite_30();
  return t10;
}
static uint64_t necrosis_bootstrap_rite_51(uint64_t l0, uint64_t l1) {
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
  void * t27;
  void * t28;
  uint64_t t29;
  void * t30;
  void * t31;
  void * t32;
  uint64_t t33;
  uint64_t t34;
  uint64_t t35;
  t0 = necrosis_bootstrap_rite_26();
  t1 = t0 - UINT64_C(1);
  l2 = t1;
  t2 = l0;
  t3 = l2;
  t4 = necrosis_bootstrap_rite_31(t2, t3);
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
  l4 = t12;
  goto b3;
b3: ;
  t13 = l3;
  t14 = l4;
  t15 = necrosis_bootstrap_signed_value(t13) < necrosis_bootstrap_signed_value(t14);
  if (t15) goto b4; else goto b11;
b4: ;
  t16 = l3;
  t17 = t16 + UINT64_C(1);
  t18 = necrosis_bootstrap_rite_34(t17);
  l5 = t18;
  t19 = l5;
  t20 = necrosis_bootstrap_signed_value(t19) <= necrosis_bootstrap_signed_value(UINT64_C(1));
  if (t20) goto b6; else goto b5;
b5: ;
  t21 = l0;
  t22 = l3;
  t23 = l5;
  t24 = necrosis_bootstrap_rite_33(t21, t22, t23);
  t25 = t24 == UINT64_C(0);
  l6 = t25;
  goto b7;
b6: ;
  l6 = 1;
  goto b7;
b7: ;
  t26 = l6;
  if (t26) goto b8; else goto b9;
b8: ;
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
      "\072\040\151\156\166\141\154\151\144\040\163\154\157\164\040\164\151\163\163\165\145"};
    t31 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t27, (uintptr_t)t31);
  t32 = necrosis_bootstrap_hold(necrosis_rt_format_join(t27));
  necrosis_rt_release(t27);
  necrosis_rt_panic(t32);
b9: ;
  goto b10;
b10: ;
  t33 = l3;
  t34 = t33 + UINT64_C(1);
  l3 = t34;
  goto b3;
b11: ;
  t35 = l2;
  return t35;
}
static uint64_t necrosis_bootstrap_rite_70(uint64_t l0, uint64_t l1) {
  uint64_t l2;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  t0 = l0;
  t1 = l1;
  t2 = necrosis_bootstrap_rite_52(UINT64_C(0), t0, t1);
  l2 = t2;
  t3 = l0;
  t4 = l1;
  necrosis_bootstrap_rite_99(t3, t4);
  t5 = l2;
  return t5;
}
static void necrosis_bootstrap_rite_84(void) {
  uint64_t l0;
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
  void * t29;
  void * t30;
  uint64_t t31;
  void * t32;
  void * t33;
  void * t34;
  uint64_t t35;
  uint64_t t36;
  uint64_t t37;
  uint64_t * t38;
  uint64_t t39;
  uint64_t t40;
  uint64_t t41;
  uint64_t t42;
  uint64_t * t43;
  uint64_t t44;
  uint64_t t45;
  uint64_t t46;
  uint64_t t47;
  uint64_t t48;
  uint64_t t49;
  void * t50;
  uint64_t t51;
  uint64_t t52;
  uint64_t t53;
  uint64_t t54;
  void * t55;
  uint64_t t56;
  uint64_t t57;
  void * t58;
  uint64_t t59;
  uint64_t t60;
  t0 = necrosis_bootstrap_rite_41();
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
  necrosis_bootstrap_rite_81();
  t3 = necrosis_bootstrap_rite_42();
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
  necrosis_bootstrap_rite_80(t6);
  t7 = &l0;
  t8 = necrosis_bootstrap_rite_58(t7);
  l1 = t8;
  l2 = UINT64_C(0);
  l3 = UINT64_C(0);
  goto b5;
b5: ;
  t9 = necrosis_bootstrap_rite_26();
  t10 = t9 != UINT64_C(0);
  if (t10) goto b6; else goto b17;
b6: ;
  t11 = l1;
  t12 = l0;
  t13 = necrosis_bootstrap_rite_63(t11, t12);
  l4 = t13;
  t14 = necrosis_bootstrap_rite_34(UINT64_C(3));
  l5 = t14;
  t15 = l5;
  t16 = t15 == UINT64_C(8);
  if (t16) goto b11; else goto b7;
b7: ;
  t17 = l5;
  t18 = necrosis_bootstrap_signed_value(t17) > necrosis_bootstrap_signed_value(UINT64_C(6));
  if (t18) goto b8; else goto b9;
b8: ;
  t19 = l5;
  t20 = necrosis_bootstrap_rite_35(t19);
  t21 = t20 != UINT64_C(0);
  l7 = t21;
  goto b10;
b9: ;
  l7 = 0;
  goto b10;
b10: ;
  t22 = l7;
  l6 = t22;
  goto b12;
b11: ;
  l6 = 1;
  goto b12;
b12: ;
  t23 = l6;
  if (t23) goto b13; else goto b16;
b13: ;
  t24 = l0;
  t25 = necrosis_bootstrap_rite_61(UINT64_C(1), UINT64_C(18446744073709551615), t24);
  t26 = l0;
  t27 = necrosis_bootstrap_rite_1(t25, t26);
  t28 = t27 == UINT64_C(0);
  if (t28) goto b14; else goto b15;
b14: ;
  t29 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t30 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t29, (uintptr_t)t30);
  t31 = l0;
  t32 = necrosis_bootstrap_hold(necrosis_rt_display_int(t31));
  necrosis_rt_vec_push_bits(t29, (uintptr_t)t32);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[32]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 31,
      "\072\040\143\157\165\154\144\040\156\157\164\040\164\162\141\143\153\040\142\157\162\162\157\167\145\144\040\162\151\164\145"};
    t33 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t29, (uintptr_t)t33);
  t34 = necrosis_bootstrap_hold(necrosis_rt_format_join(t29));
  necrosis_rt_release(t29);
  necrosis_rt_panic(t34);
b15: ;
  goto b16;
b16: ;
  t35 = l3;
  t36 = l4;
  t37 = l5;
  t38 = &l0;
  t39 = necrosis_bootstrap_rite_79(t36, t37, t38);
  t40 = t35 + t39;
  l3 = t40;
  t41 = l2;
  t42 = t41 + UINT64_C(1);
  l2 = t42;
  t43 = &l0;
  t44 = necrosis_bootstrap_rite_58(t43);
  l1 = t44;
  goto b5;
b17: ;
  necrosis_bootstrap_rite_82();
  necrosis_bootstrap_rite_24();
  t45 = necrosis_bootstrap_rite_9();
  t46 = t45 != UINT64_C(0);
  if (t46) goto b18; else goto b19;
b18: ;
  t47 = necrosis_bootstrap_rite_7();
  t48 = t47 != UINT64_C(0);
  l8 = t48;
  goto b20;
b19: ;
  l8 = 0;
  goto b20;
b20: ;
  t49 = l8;
  if (t49) goto b21; else goto b22;
b21: ;
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[30]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 29,
      "\143\150\157\157\163\145\040\157\156\145\040\157\146\040\103\040\157\162\040\115\111\122\040\157\165\164\160\165\164"};
    t50 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_panic(t50);
b22: ;
  t51 = necrosis_bootstrap_rite_7();
  t52 = t51 != UINT64_C(0);
  if (t52) goto b23; else goto b26;
b23: ;
  t53 = necrosis_bootstrap_rite_8();
  t54 = t53 == UINT64_C(0);
  if (t54) goto b24; else goto b25;
b24: ;
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[35]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 34,
      "\115\111\122\040\157\165\164\160\165\164\072\040\143\157\165\154\144\040\156\157\164\040\167\162\151\164\145\040\163\164\162\145"
      "\141\155"};
    t55 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_panic(t55);
b25: ;
  necrosis_bootstrap_rite_43();
  return;
b26: ;
  t56 = necrosis_bootstrap_rite_9();
  t57 = t56 != UINT64_C(0);
  if (t57) goto b27; else goto b28;
b27: ;
  necrosis_bootstrap_rite_83();
  necrosis_bootstrap_rite_43();
  return;
b28: ;
  necrosis_bootstrap_rite_43();
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[23]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 22,
      "\115\111\122\040\163\164\162\165\143\164\165\162\145\040\141\143\143\145\160\164\145\144"};
    t58 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_print_str(t58);
  necrosis_rt_release(t58);
  t59 = l2;
  necrosis_rt_print_int(t59);
  t60 = l3;
  necrosis_rt_print_int(t60);
  return;
}
static uint64_t necrosis_bootstrap_rite_61(uint64_t l0, uint64_t l1, uint64_t l2) {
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
  t3 = necrosis_bootstrap_rite_60(t0, t1, t2);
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
static uint64_t necrosis_bootstrap_rite_58(uint64_t * l0) {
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
  void * t9;
  void * t10;
  uint64_t * t11;
  uint64_t t12;
  void * t13;
  void * t14;
  void * t15;
  uint64_t t16;
  uint64_t t17;
  void * t18;
  void * t19;
  uint64_t * t20;
  uint64_t t21;
  void * t22;
  void * t23;
  void * t24;
  uint64_t t25;
  uint64_t t26;
  uint64_t t27;
  goto b1;
b1: ;
  if (1) goto b2; else goto b11;
b2: ;
  t0 = necrosis_bootstrap_rite_25();
  l1 = t0;
  t1 = l1;
  t2 = t1 == UINT64_C(0);
  if (t2) goto b3; else goto b4;
b3: ;
  return UINT64_C(0);
b4: ;
  t3 = l0;
  t4 = *t3;
  t5 = t4 + UINT64_C(1);
  t6 = l0;
  *t6 = t5;
  t7 = l1;
  t8 = t7 == UINT64_C(18446744073709551614);
  if (t8) goto b5; else goto b6;
b5: ;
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
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[28]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 27,
      "\072\040\151\156\166\141\154\151\144\040\125\124\106\055\070\040\157\162\040\116\125\114\040\142\171\164\145"};
    t14 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t9, (uintptr_t)t14);
  t15 = necrosis_bootstrap_hold(necrosis_rt_format_join(t9));
  necrosis_rt_release(t9);
  necrosis_rt_panic(t15);
b6: ;
  t16 = l1;
  t17 = necrosis_bootstrap_signed_value(t16) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t17) goto b7; else goto b8;
b7: ;
  t18 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t19 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t18, (uintptr_t)t19);
  t20 = l0;
  t21 = *t20;
  t22 = necrosis_bootstrap_hold(necrosis_rt_display_int(t21));
  necrosis_rt_vec_push_bits(t18, (uintptr_t)t22);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[23]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 22,
      "\072\040\143\157\165\154\144\040\156\157\164\040\162\145\141\144\040\151\156\160\165\164"};
    t23 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t18, (uintptr_t)t23);
  t24 = necrosis_bootstrap_hold(necrosis_rt_format_join(t18));
  necrosis_rt_release(t18);
  necrosis_rt_panic(t24);
b8: ;
  t25 = necrosis_bootstrap_rite_26();
  t26 = t25 != UINT64_C(0);
  if (t26) goto b9; else goto b10;
b9: ;
  t27 = necrosis_bootstrap_rite_27(UINT64_C(0));
  return t27;
b10: ;
  goto b1;
b11: ;
  return UINT64_C(0);
}
static uint64_t necrosis_bootstrap_rite_56(uint64_t l0) {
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
static uint64_t necrosis_bootstrap_rite_53(uint64_t l0, uint64_t l1) {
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
  t1 = necrosis_bootstrap_rite_39(t0);
  l2 = t1;
  t2 = l2;
  t3 = necrosis_bootstrap_signed_value(t2) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t3) goto b1; else goto b8;
b1: ;
  t4 = necrosis_bootstrap_rite_30();
  l3 = t4;
  t5 = l3;
  t6 = l1;
  t7 = necrosis_bootstrap_rite_52(UINT64_C(1), t5, t6);
  t8 = necrosis_rt_rem(t7, UINT64_C(32768));
  l4 = t8;
  t9 = l4;
  t10 = necrosis_bootstrap_signed_value(t9) > necrosis_bootstrap_signed_value(UINT64_C(6));
  if (t10) goto b2; else goto b3;
b2: ;
  t11 = l4;
  t12 = necrosis_bootstrap_rite_37(t11);
  t13 = t12 != UINT64_C(0);
  l5 = t13;
  goto b4;
b3: ;
  l5 = 0;
  goto b4;
b4: ;
  t14 = l5;
  if (t14) goto b5; else goto b6;
b5: ;
  t15 = l3;
  t16 = l1;
  necrosis_bootstrap_rite_102(t15, t16);
  goto b7;
b6: ;
  t17 = l3;
  t18 = l1;
  necrosis_bootstrap_rite_96(t17, t18);
  goto b7;
b7: ;
  t19 = l4;
  return t19;
b8: ;
  t20 = l2;
  t21 = t20 == UINT64_C(0);
  if (t21) goto b9; else goto b10;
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
static uint64_t necrosis_bootstrap_rite_67(uint64_t l0, uint64_t l1) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  t0 = l0;
  t1 = necrosis_bootstrap_rite_26();
  t2 = necrosis_bootstrap_signed_value(t0) >= necrosis_bootstrap_signed_value(t1);
  if (t2) goto b1; else goto b2;
b1: ;
  return UINT64_C(1);
b2: ;
  t3 = l0;
  t4 = l1;
  t5 = necrosis_bootstrap_rite_53(t3, t4);
  return t5;
}
static uint64_t necrosis_bootstrap_rite_71(uint64_t l0, uint64_t l1) {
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
  t1 = necrosis_bootstrap_rite_37(t0);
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
static uint64_t necrosis_bootstrap_rite_72(uint64_t l0, uint64_t l1, uint64_t l2) {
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
  t0 = l0;
  t1 = necrosis_bootstrap_rite_40(t0);
  t2 = t1 != UINT64_C(0);
  if (t2) goto b1; else goto b4;
b1: ;
  t3 = necrosis_bootstrap_rite_30();
  l3 = t3;
  t4 = l2;
  t5 = !t4;
  if (t5) goto b2; else goto b3;
b2: ;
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
b3: ;
  t12 = l3;
  t13 = l1;
  t14 = necrosis_bootstrap_rite_52(UINT64_C(1), t12, t13);
  t15 = necrosis_rt_rem(t14, UINT64_C(32768));
  l4 = t15;
  t16 = l3;
  t17 = l1;
  necrosis_bootstrap_rite_96(t16, t17);
  t18 = l4;
  t19 = necrosis_bootstrap_rite_35(t18);
  t20 = l1;
  t21 = necrosis_bootstrap_rite_71(t19, t20);
  return t21;
b4: ;
  t22 = l0;
  t23 = necrosis_bootstrap_rite_39(t22);
  l5 = t23;
  t24 = l5;
  t25 = necrosis_bootstrap_signed_value(t24) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t25) goto b5; else goto b9;
b5: ;
  t26 = necrosis_bootstrap_rite_30();
  l6 = t26;
  t27 = l6;
  t28 = l1;
  t29 = necrosis_bootstrap_rite_52(UINT64_C(1), t27, t28);
  t30 = necrosis_rt_rem(t29, UINT64_C(32768));
  l7 = t30;
  t31 = l7;
  t32 = l1;
  t33 = necrosis_bootstrap_rite_71(t31, t32);
  l8 = t33;
  t34 = l2;
  if (t34) goto b6; else goto b7;
b6: ;
  t35 = l6;
  t36 = l1;
  necrosis_bootstrap_rite_102(t35, t36);
  goto b8;
b7: ;
  t37 = l6;
  t38 = l1;
  necrosis_bootstrap_rite_104(t37, t38, 0);
  goto b8;
b8: ;
  t39 = l8;
  return t39;
b9: ;
  t40 = l0;
  t41 = l1;
  t42 = necrosis_bootstrap_rite_61(t40, UINT64_C(18446744073709551615), t41);
  l9 = t42;
  t43 = l9;
  t44 = l1;
  t45 = necrosis_bootstrap_rite_52(UINT64_C(0), t43, t44);
  t46 = l1;
  t47 = necrosis_bootstrap_rite_71(t45, t46);
  l10 = t47;
  t48 = l2;
  if (t48) goto b10; else goto b11;
b10: ;
  t49 = l9;
  t50 = l1;
  necrosis_bootstrap_rite_99(t49, t50);
  goto b12;
b11: ;
  t51 = l9;
  necrosis_bootstrap_rite_101(t51);
  goto b12;
b12: ;
  t52 = l10;
  return t52;
}
static uint64_t necrosis_bootstrap_rite_78(uint64_t l0, uint64_t * l1, uint64_t l2) {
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
  t0 = necrosis_bootstrap_rite_27(UINT64_C(5));
  t1 = t0 == UINT64_C(34);
  l3 = t1;
  t2 = l1;
  t3 = necrosis_bootstrap_rite_59(t2);
  t4 = t3 != UINT64_C(3);
  if (t4) goto b2; else goto b1;
b1: ;
  t5 = necrosis_bootstrap_rite_26();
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
  if (t17) goto b9; else goto b14;
b9: ;
  t18 = necrosis_bootstrap_rite_12();
  t19 = t18 == UINT64_C(0);
  if (t19) goto b10; else goto b11;
b10: ;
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
b11: ;
  t27 = necrosis_bootstrap_rite_13();
  t28 = t27 == UINT64_C(0);
  if (t28) goto b12; else goto b13;
b12: ;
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
b13: ;
  goto b14;
b14: ;
  t36 = l1;
  t37 = necrosis_bootstrap_rite_59(t36);
  t38 = t37 != UINT64_C(4);
  if (t38) goto b16; else goto b15;
b15: ;
  t39 = necrosis_bootstrap_rite_26();
  t40 = t39 - UINT64_C(1);
  t41 = l0;
  t42 = necrosis_bootstrap_signed_value(t40) < necrosis_bootstrap_signed_value(t41);
  l6 = t42;
  goto b17;
b16: ;
  l6 = 1;
  goto b17;
b17: ;
  t43 = l6;
  if (t43) goto b18; else goto b19;
b18: ;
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
b19: ;
  t51 = l1;
  t52 = *t51;
  t53 = necrosis_bootstrap_rite_51(UINT64_C(0), t52);
  return t53;
}
static uint64_t necrosis_bootstrap_rite_79(uint64_t l0, uint64_t l1, uint64_t * l2) {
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
  uint64_t t24;
  uint64_t * t25;
  uint64_t t26;
  uint64_t t27;
  uint64_t * t28;
  uint64_t t29;
  uint64_t t30;
  uint64_t t31;
  uint64_t * t32;
  uint64_t t33;
  uint64_t t34;
  void * t35;
  void * t36;
  uint64_t * t37;
  uint64_t t38;
  void * t39;
  void * t40;
  void * t41;
  uint64_t * t42;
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
  uint64_t * t65;
  uint64_t t66;
  uint64_t * t67;
  uint64_t t68;
  uint64_t t69;
  uint64_t t70;
  uint64_t * t71;
  uint64_t t72;
  uint64_t * t73;
  uint64_t t74;
  uint64_t * t75;
  uint64_t t76;
  uint64_t t77;
  uint64_t t78;
  uint64_t t79;
  uint64_t t80;
  uint64_t t81;
  uint64_t t82;
  uint64_t t83;
  uint64_t t84;
  uint64_t * t85;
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
  void * t102;
  void * t103;
  uint64_t * t104;
  uint64_t t105;
  void * t106;
  void * t107;
  void * t108;
  uint64_t t109;
  uint64_t t110;
  uint64_t t111;
  uint64_t t112;
  uint64_t t113;
  uint64_t * t114;
  uint64_t t115;
  uint64_t t116;
  uint64_t * t117;
  uint64_t t118;
  uint64_t t119;
  uint64_t t120;
  uint64_t t121;
  uint64_t t122;
  uint64_t * t123;
  uint64_t t124;
  uint64_t * t125;
  uint64_t * t126;
  uint64_t t127;
  uint64_t t128;
  uint64_t t129;
  uint64_t t130;
  uint64_t t131;
  void * t132;
  void * t133;
  uint64_t * t134;
  uint64_t t135;
  void * t136;
  void * t137;
  void * t138;
  uint64_t t139;
  uint64_t t140;
  uint64_t t141;
  uint64_t t142;
  uint64_t t143;
  uint64_t t144;
  uint64_t t145;
  uint64_t t146;
  void * t147;
  void * t148;
  uint64_t * t149;
  uint64_t t150;
  void * t151;
  void * t152;
  void * t153;
  uint64_t t154;
  uint64_t t155;
  uint64_t t156;
  void * t157;
  void * t158;
  uint64_t * t159;
  uint64_t t160;
  void * t161;
  void * t162;
  void * t163;
  uint64_t t164;
  uint64_t t165;
  void * t166;
  void * t167;
  uint64_t * t168;
  uint64_t t169;
  void * t170;
  void * t171;
  void * t172;
  uint64_t * t173;
  uint64_t t174;
  uint64_t t175;
  uint64_t t176;
  t0 = necrosis_bootstrap_rite_27(UINT64_C(5));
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
  t18 = necrosis_bootstrap_rite_78(t16, t17, 0);
  l6 = t18;
  t19 = l3;
  if (t19) goto b9; else goto b14;
b9: ;
  t20 = l0;
  l7 = UINT64_C(0);
  l8 = t20;
  goto b10;
b10: ;
  t21 = l7;
  t22 = l8;
  t23 = necrosis_bootstrap_signed_value(t21) < necrosis_bootstrap_signed_value(t22);
  if (t23) goto b11; else goto b13;
b11: ;
  t24 = l7;
  t25 = l2;
  t26 = *t25;
  t27 = necrosis_bootstrap_rite_52(UINT64_C(0), t24, t26);
  t28 = l2;
  t29 = *t28;
  necrosis_bootstrap_rite_54(t27, UINT64_C(2), t29);
  goto b12;
b12: ;
  t30 = l7;
  t31 = t30 + UINT64_C(1);
  l7 = t31;
  goto b10;
b13: ;
  goto b14;
b14: ;
  t32 = l2;
  t33 = necrosis_bootstrap_rite_59(t32);
  t34 = t33 != UINT64_C(5);
  if (t34) goto b15; else goto b16;
b15: ;
  t35 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t36 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t35, (uintptr_t)t36);
  t37 = l2;
  t38 = *t37;
  t39 = necrosis_bootstrap_hold(necrosis_rt_display_int(t38));
  necrosis_rt_vec_push_bits(t35, (uintptr_t)t39);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[23]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 22,
      "\072\040\145\170\160\145\143\164\145\144\040\164\145\155\160\163\040\164\141\142\154\145"};
    t40 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t35, (uintptr_t)t40);
  t41 = necrosis_bootstrap_hold(necrosis_rt_format_join(t35));
  necrosis_rt_release(t35);
  necrosis_rt_panic(t41);
b16: ;
  t42 = l2;
  t43 = *t42;
  t44 = necrosis_bootstrap_rite_51(UINT64_C(1), t43);
  l9 = t44;
  t45 = l9;
  l10 = t45;
  t46 = l1;
  t47 = t46 == UINT64_C(8);
  if (t47) goto b21; else goto b17;
b17: ;
  t48 = l1;
  t49 = necrosis_bootstrap_signed_value(t48) > necrosis_bootstrap_signed_value(UINT64_C(6));
  if (t49) goto b18; else goto b19;
b18: ;
  t50 = l1;
  t51 = necrosis_bootstrap_rite_35(t50);
  t52 = t51 != UINT64_C(0);
  l12 = t52;
  goto b20;
b19: ;
  l12 = 0;
  goto b20;
b20: ;
  t53 = l12;
  l11 = t53;
  goto b22;
b21: ;
  l11 = 1;
  goto b22;
b22: ;
  t54 = l11;
  l13 = t54;
  t55 = l10;
  necrosis_bootstrap_rite_92(t55);
  l14 = UINT64_C(0);
  l15 = UINT64_C(0);
  t56 = l2;
  t57 = necrosis_bootstrap_rite_59(t56);
  l16 = t57;
  goto b23;
b23: ;
  t58 = l16;
  t59 = t58 == UINT64_C(6);
  if (t59) goto b24; else goto b25;
b24: ;
  t60 = necrosis_bootstrap_rite_26();
  t61 = t60 == UINT64_C(1);
  l17 = t61;
  goto b26;
b25: ;
  l17 = 0;
  goto b26;
b26: ;
  t62 = l17;
  if (t62) goto b27; else goto b62;
b27: ;
  necrosis_bootstrap_rite_93();
  t63 = l14;
  t64 = t63 + UINT64_C(1);
  l14 = t64;
  t65 = l2;
  t66 = necrosis_bootstrap_rite_59(t65);
  l16 = t66;
  t67 = l2;
  t68 = *t67;
  l18 = t68;
  goto b28;
b28: ;
  t69 = l16;
  t70 = t69 == UINT64_C(8);
  if (t70) goto b29; else goto b30;
b29: ;
  t71 = l2;
  t72 = *t71;
  t73 = &l10;
  t74 = l13;
  necrosis_bootstrap_rite_75(t72, t73, t74);
  t75 = l2;
  t76 = necrosis_bootstrap_rite_59(t75);
  l16 = t76;
  goto b28;
b30: ;
  t77 = l16;
  t78 = t77 == UINT64_C(9);
  l19 = t78;
  t79 = l19;
  if (t79) goto b31; else goto b56;
b31: ;
  t80 = l3;
  if (t80) goto b33; else goto b32;
b32: ;
  t81 = l14;
  t82 = t81 != UINT64_C(1);
  l20 = t82;
  goto b34;
b33: ;
  l20 = 1;
  goto b34;
b34: ;
  t83 = l20;
  if (t83) goto b36; else goto b35;
b35: ;
  t84 = l18;
  t85 = l2;
  t86 = *t85;
  t87 = t84 != t86;
  l21 = t87;
  goto b37;
b36: ;
  l21 = 1;
  goto b37;
b37: ;
  t88 = l21;
  if (t88) goto b39; else goto b38;
b38: ;
  t89 = l9;
  t90 = t89 != UINT64_C(0);
  l22 = t90;
  goto b40;
b39: ;
  l22 = 1;
  goto b40;
b40: ;
  t91 = l22;
  if (t91) goto b42; else goto b41;
b41: ;
  t92 = l6;
  t93 = l0;
  t94 = t92 != t93;
  l23 = t94;
  goto b43;
b42: ;
  l23 = 1;
  goto b43;
b43: ;
  t95 = l23;
  if (t95) goto b48; else goto b44;
b44: ;
  t96 = l1;
  t97 = t96 != UINT64_C(2);
  if (t97) goto b45; else goto b46;
b45: ;
  t98 = l1;
  t99 = t98 != UINT64_C(1);
  l25 = t99;
  goto b47;
b46: ;
  l25 = 0;
  goto b47;
b47: ;
  t100 = l25;
  l24 = t100;
  goto b49;
b48: ;
  l24 = 1;
  goto b49;
b49: ;
  t101 = l24;
  if (t101) goto b50; else goto b51;
b50: ;
  t102 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t103 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t102, (uintptr_t)t103);
  t104 = l2;
  t105 = *t104;
  t106 = necrosis_bootstrap_hold(necrosis_rt_display_int(t105));
  necrosis_rt_vec_push_bits(t102, (uintptr_t)t106);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[65]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 64,
      "\072\040\145\170\164\145\162\156\141\154\040\103\040\162\151\164\145\040\162\145\161\165\151\162\145\163\040\141\156\040\151\156"
      "\164\145\147\145\162\057\166\157\151\144\040\163\151\147\156\141\164\165\162\145\040\141\156\144\040\156\157\040\142\157\144\171"};
    t107 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t102, (uintptr_t)t107);
  t108 = necrosis_bootstrap_hold(necrosis_rt_format_join(t102));
  necrosis_rt_release(t102);
  necrosis_rt_panic(t108);
b51: ;
  t109 = l0;
  l26 = UINT64_C(0);
  l27 = t109;
  goto b52;
b52: ;
  t110 = l26;
  t111 = l27;
  t112 = necrosis_bootstrap_signed_value(t110) < necrosis_bootstrap_signed_value(t111);
  if (t112) goto b53; else goto b55;
b53: ;
  t113 = l26;
  t114 = l2;
  t115 = *t114;
  t116 = necrosis_bootstrap_rite_52(UINT64_C(0), t113, t115);
  t117 = l2;
  t118 = *t117;
  necrosis_bootstrap_rite_54(t116, UINT64_C(2), t118);
  goto b54;
b54: ;
  t119 = l26;
  t120 = t119 + UINT64_C(1);
  l26 = t120;
  goto b52;
b55: ;
  goto b56;
b56: ;
  t121 = l16;
  t122 = l1;
  t123 = l2;
  t124 = *t123;
  t125 = &l15;
  necrosis_bootstrap_rite_77(t121, t122, t124, t125);
  t126 = l2;
  t127 = necrosis_bootstrap_rite_59(t126);
  l16 = t127;
  t128 = l19;
  if (t128) goto b57; else goto b58;
b57: ;
  t129 = l16;
  t130 = t129 != UINT64_C(7);
  l28 = t130;
  goto b59;
b58: ;
  l28 = 0;
  goto b59;
b59: ;
  t131 = l28;
  if (t131) goto b60; else goto b61;
b60: ;
  t132 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t133 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t132, (uintptr_t)t133);
  t134 = l2;
  t135 = *t134;
  t136 = necrosis_bootstrap_hold(necrosis_rt_display_int(t135));
  necrosis_rt_vec_push_bits(t132, (uintptr_t)t136);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[42]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 41,
      "\072\040\145\170\164\145\162\156\141\154\040\103\040\162\151\164\145\040\143\141\156\156\157\164\040\150\141\166\145\040\155\157"
      "\162\145\040\142\154\157\143\153\163"};
    t137 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t132, (uintptr_t)t137);
  t138 = necrosis_bootstrap_hold(necrosis_rt_format_join(t132));
  necrosis_rt_release(t132);
  necrosis_rt_panic(t138);
b61: ;
  goto b23;
b62: ;
  t139 = l16;
  t140 = t139 != UINT64_C(7);
  if (t140) goto b64; else goto b63;
b63: ;
  t141 = necrosis_bootstrap_rite_26();
  t142 = t141 != UINT64_C(1);
  l29 = t142;
  goto b65;
b64: ;
  l29 = 1;
  goto b65;
b65: ;
  t143 = l29;
  if (t143) goto b67; else goto b66;
b66: ;
  t144 = l14;
  t145 = t144 == UINT64_C(0);
  l30 = t145;
  goto b68;
b67: ;
  l30 = 1;
  goto b68;
b68: ;
  t146 = l30;
  if (t146) goto b69; else goto b70;
b69: ;
  t147 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t148 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t147, (uintptr_t)t148);
  t149 = l2;
  t150 = *t149;
  t151 = necrosis_bootstrap_hold(necrosis_rt_display_int(t150));
  necrosis_rt_vec_push_bits(t147, (uintptr_t)t151);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[24]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 23,
      "\072\040\145\170\160\145\143\164\145\144\040\142\154\157\143\153\040\157\162\040\145\156\144"};
    t152 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t147, (uintptr_t)t152);
  t153 = necrosis_bootstrap_hold(necrosis_rt_format_join(t147));
  necrosis_rt_release(t147);
  necrosis_rt_panic(t153);
b70: ;
  t154 = l15;
  t155 = l14;
  t156 = necrosis_bootstrap_signed_value(t154) >= necrosis_bootstrap_signed_value(t155);
  if (t156) goto b71; else goto b72;
b71: ;
  t157 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t158 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t157, (uintptr_t)t158);
  t159 = l2;
  t160 = *t159;
  t161 = necrosis_bootstrap_hold(necrosis_rt_display_int(t160));
  necrosis_rt_vec_push_bits(t157, (uintptr_t)t161);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[28]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 27,
      "\072\040\142\154\157\143\153\040\164\141\162\147\145\164\040\157\165\164\040\157\146\040\162\141\156\147\145"};
    t162 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t157, (uintptr_t)t162);
  t163 = necrosis_bootstrap_hold(necrosis_rt_format_join(t157));
  necrosis_rt_release(t157);
  necrosis_rt_panic(t163);
b72: ;
  t164 = l10;
  t165 = t164 != UINT64_C(0);
  if (t165) goto b73; else goto b74;
b73: ;
  t166 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t167 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t166, (uintptr_t)t167);
  t168 = l2;
  t169 = *t168;
  t170 = necrosis_bootstrap_hold(necrosis_rt_display_int(t169));
  necrosis_rt_vec_push_bits(t166, (uintptr_t)t170);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[30]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 29,
      "\072\040\164\145\155\160\157\162\141\162\171\040\150\141\163\040\156\157\040\144\145\146\151\156\151\164\151\157\156"};
    t171 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t166, (uintptr_t)t171);
  t172 = necrosis_bootstrap_hold(necrosis_rt_format_join(t166));
  necrosis_rt_release(t166);
  necrosis_rt_panic(t172);
b74: ;
  t173 = l2;
  t174 = *t173;
  t175 = l0;
  necrosis_bootstrap_rite_139(t174, t175);
  t176 = l14;
  return t176;
}
static uint64_t necrosis_bootstrap_rite_74(uint64_t l0, uint64_t l1) {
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
  t1 = necrosis_bootstrap_rite_39(t0);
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
  t9 = necrosis_bootstrap_rite_30();
  return t9;
}
static uint64_t necrosis_bootstrap_rite_73(uint64_t l0, uint64_t l1) {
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
  t2 = necrosis_bootstrap_rite_53(t0, t1);
  t3 = necrosis_bootstrap_rite_35(t2);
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
static uint64_t necrosis_bootstrap_rite_59(uint64_t * l0) {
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
  t1 = necrosis_bootstrap_rite_58(t0);
  l1 = t1;
  t2 = necrosis_bootstrap_rite_26();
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
static uint64_t necrosis_bootstrap_rite_66(uint64_t l0) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  t0 = necrosis_bootstrap_rite_27(UINT64_C(3));
  t1 = t0 == UINT64_C(30);
  if (t1) goto b1; else goto b2;
b1: ;
  return UINT64_C(1);
b2: ;
  t2 = l0;
  t3 = necrosis_bootstrap_rite_61(UINT64_C(3), UINT64_C(18446744073709551615), t2);
  t4 = l0;
  t5 = necrosis_bootstrap_rite_52(UINT64_C(1), t3, t4);
  t6 = necrosis_rt_rem(t5, UINT64_C(32768));
  return t6;
}
static void necrosis_bootstrap_rite_54(uint64_t l0, uint64_t l1, uint64_t l2) {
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
static void necrosis_bootstrap_rite_82(void) {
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
  t0 = necrosis_bootstrap_rite_4();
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
  t6 = necrosis_bootstrap_rite_59(t5);
  l2 = t6;
  t7 = l2;
  t8 = l1;
  t9 = necrosis_bootstrap_rite_63(t7, t8);
  l3 = t9;
  t10 = necrosis_bootstrap_rite_34(UINT64_C(3));
  l4 = t10;
  t11 = l3;
  t12 = l4;
  t13 = &l1;
  t14 = necrosis_bootstrap_rite_79(t11, t12, t13);
  l5 = t14;
  t15 = necrosis_bootstrap_rite_4();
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
static uint64_t necrosis_bootstrap_rite_52(uint64_t l0, uint64_t l1, uint64_t l2) {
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
  t2 = necrosis_bootstrap_rite_32(t0, t1);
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
static void necrosis_bootstrap_rite_62(uint64_t l0, uint64_t l1) {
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
  t1 = necrosis_bootstrap_rite_28(t0);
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
  t11 = necrosis_bootstrap_rite_61(t9, UINT64_C(0), t10);
  l2 = t11;
  t12 = l0;
  t13 = l1;
  t14 = necrosis_bootstrap_rite_61(t12, UINT64_C(1), t13);
  l3 = t14;
  t15 = l0;
  t16 = l1;
  t17 = necrosis_bootstrap_rite_61(t15, UINT64_C(2), t16);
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
static void necrosis_bootstrap_rite_77(uint64_t l0, uint64_t l1, uint64_t l2, uint64_t * l3) {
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
  uint64_t * t50;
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
  uint64_t * t62;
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
  uint64_t t87;
  void * t88;
  void * t89;
  uint64_t t90;
  void * t91;
  void * t92;
  void * t93;
  uint64_t t94;
  uint64_t * t95;
  uint64_t t96;
  uint64_t t97;
  uint64_t t98;
  uint64_t t99;
  uint64_t t100;
  uint64_t t101;
  uint64_t * t102;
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
  void * t116;
  void * t117;
  uint64_t t118;
  void * t119;
  void * t120;
  void * t121;
  t0 = necrosis_bootstrap_rite_26();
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
  t12 = necrosis_bootstrap_rite_53(UINT64_C(1), t11);
  t13 = l2;
  necrosis_bootstrap_rite_54(t12, UINT64_C(6), t13);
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
  necrosis_bootstrap_rite_54(UINT64_C(1), t19, t20);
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
  if (t25) goto b19; else goto b28;
b19: ;
  t26 = l2;
  t27 = necrosis_bootstrap_rite_53(UINT64_C(1), t26);
  t28 = l1;
  t29 = l2;
  necrosis_bootstrap_rite_54(t27, t28, t29);
  t30 = l1;
  t31 = t30 == UINT64_C(8);
  if (t31) goto b20; else goto b21;
b20: ;
  t32 = l2;
  t33 = necrosis_bootstrap_rite_74(UINT64_C(1), t32);
  t34 = l2;
  necrosis_bootstrap_rite_129(t33, UINT64_C(18446744073709551615), UINT64_C(0), UINT64_C(1), t34);
  goto b27;
b21: ;
  t35 = l1;
  t36 = necrosis_bootstrap_signed_value(t35) > necrosis_bootstrap_signed_value(UINT64_C(6));
  if (t36) goto b22; else goto b23;
b22: ;
  t37 = l1;
  t38 = necrosis_bootstrap_rite_35(t37);
  t39 = t38 != UINT64_C(0);
  l9 = t39;
  goto b24;
b23: ;
  l9 = 0;
  goto b24;
b24: ;
  t40 = l9;
  if (t40) goto b25; else goto b26;
b25: ;
  t41 = l2;
  t42 = necrosis_bootstrap_rite_74(UINT64_C(1), t41);
  t43 = l2;
  necrosis_bootstrap_rite_118(t42, t43);
  goto b26;
b26: ;
  goto b27;
b27: ;
  return;
b28: ;
  t44 = l0;
  t45 = t44 == UINT64_C(12);
  if (t45) goto b29; else goto b30;
b29: ;
  t46 = l4;
  t47 = t46 == UINT64_C(2);
  l10 = t47;
  goto b31;
b30: ;
  l10 = 0;
  goto b31;
b31: ;
  t48 = l10;
  if (t48) goto b32; else goto b33;
b32: ;
  t49 = l2;
  t50 = l3;
  necrosis_bootstrap_rite_76(UINT64_C(1), t49, t50);
  return;
b33: ;
  t51 = l0;
  t52 = t51 == UINT64_C(13);
  if (t52) goto b34; else goto b35;
b34: ;
  t53 = l4;
  t54 = t53 == UINT64_C(4);
  l11 = t54;
  goto b36;
b35: ;
  l11 = 0;
  goto b36;
b36: ;
  t55 = l11;
  if (t55) goto b37; else goto b38;
b37: ;
  t56 = l2;
  t57 = necrosis_bootstrap_rite_53(UINT64_C(1), t56);
  t58 = l2;
  necrosis_bootstrap_rite_54(t57, UINT64_C(3), t58);
  t59 = l2;
  t60 = l3;
  necrosis_bootstrap_rite_76(UINT64_C(2), t59, t60);
  t61 = l2;
  t62 = l3;
  necrosis_bootstrap_rite_76(UINT64_C(3), t61, t62);
  return;
b38: ;
  t63 = l0;
  t64 = t63 == UINT64_C(14);
  if (t64) goto b39; else goto b40;
b39: ;
  t65 = l4;
  t66 = necrosis_bootstrap_signed_value(t65) >= necrosis_bootstrap_signed_value(UINT64_C(3));
  l12 = t66;
  goto b41;
b40: ;
  l12 = 0;
  goto b41;
b41: ;
  t67 = l12;
  if (t67) goto b42; else goto b43;
b42: ;
  t68 = l4;
  t69 = necrosis_rt_rem(t68, UINT64_C(2));
  t70 = t69 == UINT64_C(1);
  l13 = t70;
  goto b44;
b43: ;
  l13 = 0;
  goto b44;
b44: ;
  t71 = l13;
  if (t71) goto b45; else goto b56;
b45: ;
  t72 = l2;
  t73 = necrosis_bootstrap_rite_53(UINT64_C(1), t72);
  l14 = t73;
  t74 = l14;
  t75 = t74 != UINT64_C(2);
  if (t75) goto b46; else goto b47;
b46: ;
  t76 = l14;
  t77 = t76 != UINT64_C(3);
  l15 = t77;
  goto b48;
b47: ;
  l15 = 0;
  goto b48;
b48: ;
  t78 = l15;
  if (t78) goto b49; else goto b50;
b49: ;
  t79 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t80 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t79, (uintptr_t)t80);
  t81 = l2;
  t82 = necrosis_bootstrap_hold(necrosis_rt_display_int(t81));
  necrosis_rt_vec_push_bits(t79, (uintptr_t)t82);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[24]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 23,
      "\072\040\151\156\166\141\154\151\144\040\163\167\151\164\143\150\040\164\151\163\163\165\145"};
    t83 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t79, (uintptr_t)t83);
  t84 = necrosis_bootstrap_hold(necrosis_rt_format_join(t79));
  necrosis_rt_release(t79);
  necrosis_rt_panic(t84);
b50: ;
  t85 = l14;
  t86 = necrosis_bootstrap_rite_5(t85);
  t87 = t86 != UINT64_C(1);
  if (t87) goto b51; else goto b52;
b51: ;
  t88 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t89 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t88, (uintptr_t)t89);
  t90 = l2;
  t91 = necrosis_bootstrap_hold(necrosis_rt_display_int(t90));
  necrosis_rt_vec_push_bits(t88, (uintptr_t)t91);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[34]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 33,
      "\072\040\151\156\166\141\154\151\144\040\157\162\040\144\165\160\154\151\143\141\164\145\040\163\167\151\164\143\150\040\153\145"
      "\171"};
    t92 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t88, (uintptr_t)t92);
  t93 = necrosis_bootstrap_hold(necrosis_rt_format_join(t88));
  necrosis_rt_release(t88);
  necrosis_rt_panic(t93);
b52: ;
  t94 = l2;
  t95 = l3;
  necrosis_bootstrap_rite_76(UINT64_C(2), t94, t95);
  l16 = UINT64_C(3);
  goto b53;
b53: ;
  t96 = l16;
  t97 = l4;
  t98 = necrosis_bootstrap_signed_value(t96) < necrosis_bootstrap_signed_value(t97);
  if (t98) goto b54; else goto b55;
b54: ;
  t99 = l16;
  t100 = t99 + UINT64_C(1);
  t101 = l2;
  t102 = l3;
  necrosis_bootstrap_rite_76(t100, t101, t102);
  t103 = l16;
  t104 = t103 + UINT64_C(2);
  l16 = t104;
  goto b53;
b55: ;
  return;
b56: ;
  t105 = l0;
  t106 = necrosis_bootstrap_signed_value(t105) < necrosis_bootstrap_signed_value(UINT64_C(9));
  if (t106) goto b58; else goto b57;
b57: ;
  t107 = l0;
  t108 = necrosis_bootstrap_signed_value(t107) > necrosis_bootstrap_signed_value(UINT64_C(14));
  l17 = t108;
  goto b59;
b58: ;
  l17 = 1;
  goto b59;
b59: ;
  t109 = l17;
  if (t109) goto b60; else goto b61;
b60: ;
  t110 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t111 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t110, (uintptr_t)t111);
  t112 = l2;
  t113 = necrosis_bootstrap_hold(necrosis_rt_display_int(t112));
  necrosis_rt_vec_push_bits(t110, (uintptr_t)t113);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[21]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 20,
      "\072\040\165\156\153\156\157\167\156\040\164\145\162\155\151\156\141\164\157\162"};
    t114 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t110, (uintptr_t)t114);
  t115 = necrosis_bootstrap_hold(necrosis_rt_format_join(t110));
  necrosis_rt_release(t110);
  necrosis_rt_panic(t115);
b61: ;
  t116 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t117 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t116, (uintptr_t)t117);
  t118 = l2;
  t119 = necrosis_bootstrap_hold(necrosis_rt_display_int(t118));
  necrosis_rt_vec_push_bits(t116, (uintptr_t)t119);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[25]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 24,
      "\072\040\167\162\157\156\147\040\164\145\162\155\151\156\141\164\157\162\040\141\162\151\164\171"};
    t120 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t116, (uintptr_t)t120);
  t121 = necrosis_bootstrap_hold(necrosis_rt_format_join(t116));
  necrosis_rt_release(t116);
  necrosis_rt_panic(t121);
}
static uint64_t necrosis_bootstrap_rite_69(uint64_t l0, uint64_t l1) {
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
  void * t20;
  void * t21;
  uint64_t t22;
  void * t23;
  void * t24;
  uint64_t t25;
  void * t26;
  void * t27;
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
  void * t49;
  void * t50;
  uint64_t t51;
  void * t52;
  void * t53;
  void * t54;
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
  void * t65;
  void * t66;
  uint64_t t67;
  void * t68;
  void * t69;
  void * t70;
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
  void * t89;
  void * t90;
  uint64_t t91;
  void * t92;
  void * t93;
  void * t94;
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
  t0 = necrosis_bootstrap_rite_48(UINT64_C(4));
  l2 = t0;
  t1 = l2;
  t2 = t1 == UINT64_C(18446744073709551614);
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
      "\072\040\151\156\166\141\154\151\144\040\162\151\164\145\040\163\171\155\142\157\154"};
    t7 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t3, (uintptr_t)t7);
  t8 = necrosis_bootstrap_hold(necrosis_rt_format_join(t3));
  necrosis_rt_release(t3);
  necrosis_rt_panic(t8);
b2: ;
  t9 = necrosis_bootstrap_rite_26();
  t10 = t9 - UINT64_C(5);
  l3 = t10;
  t11 = l2;
  t12 = t11 == UINT64_C(18446744073709551615);
  if (t12) goto b3; else goto b4;
b3: ;
  t13 = l0;
  t14 = l1;
  t15 = necrosis_bootstrap_rite_68(t13, t14);
  return t15;
b4: ;
  t16 = l2;
  t17 = necrosis_bootstrap_rite_49(t16);
  l4 = t17;
  t18 = l4;
  t19 = necrosis_bootstrap_signed_value(t18) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t19) goto b5; else goto b6;
b5: ;
  t20 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t21 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t20, (uintptr_t)t21);
  t22 = l0;
  t23 = necrosis_bootstrap_hold(necrosis_rt_display_int(t22));
  necrosis_rt_vec_push_bits(t20, (uintptr_t)t23);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[29]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 28,
      "\072\040\143\141\154\154\040\164\141\162\147\145\164\163\040\165\156\153\156\157\167\156\040\162\151\164\145\040"};
    t24 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t20, (uintptr_t)t24);
  t25 = l2;
  t26 = necrosis_bootstrap_hold(necrosis_rt_display_int(t25));
  necrosis_rt_vec_push_bits(t20, (uintptr_t)t26);
  t27 = necrosis_bootstrap_hold(necrosis_rt_format_join(t20));
  necrosis_rt_release(t20);
  necrosis_rt_panic(t27);
b6: ;
  t28 = l4;
  t29 = l3;
  t30 = t28 != t29;
  if (t30) goto b7; else goto b8;
b7: ;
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
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[28]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 27,
      "\072\040\167\162\157\156\147\040\162\151\164\145\040\141\162\147\165\155\145\156\164\040\143\157\165\156\164"};
    t35 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t31, (uintptr_t)t35);
  t36 = necrosis_bootstrap_hold(necrosis_rt_format_join(t31));
  necrosis_rt_release(t31);
  necrosis_rt_panic(t36);
b8: ;
  t37 = l3;
  l5 = UINT64_C(0);
  l6 = t37;
  goto b9;
b9: ;
  t38 = l5;
  t39 = l6;
  t40 = necrosis_bootstrap_signed_value(t38) < necrosis_bootstrap_signed_value(t39);
  if (t40) goto b10; else goto b14;
b10: ;
  t41 = l5;
  t42 = t41 + UINT64_C(5);
  t43 = l0;
  t44 = necrosis_bootstrap_rite_53(t42, t43);
  t45 = l5;
  t46 = t45 + UINT64_C(1);
  t47 = necrosis_bootstrap_rite_50(t46);
  t48 = t44 != t47;
  if (t48) goto b11; else goto b12;
b11: ;
  t49 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t50 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t49, (uintptr_t)t50);
  t51 = l0;
  t52 = necrosis_bootstrap_hold(necrosis_rt_display_int(t51));
  necrosis_rt_vec_push_bits(t49, (uintptr_t)t52);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[32]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 31,
      "\072\040\162\151\164\145\040\141\162\147\165\155\145\156\164\040\164\151\163\163\165\145\040\155\151\163\155\141\164\143\150"};
    t53 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t49, (uintptr_t)t53);
  t54 = necrosis_bootstrap_hold(necrosis_rt_format_join(t49));
  necrosis_rt_release(t49);
  necrosis_rt_panic(t54);
b12: ;
  goto b13;
b13: ;
  t55 = l5;
  t56 = t55 + UINT64_C(1);
  l5 = t56;
  goto b9;
b14: ;
  t57 = l3;
  t58 = l0;
  necrosis_bootstrap_rite_65(t57, t58);
  t59 = necrosis_bootstrap_rite_50(UINT64_C(0));
  l7 = t59;
  t60 = necrosis_bootstrap_rite_27(UINT64_C(3));
  t61 = t60 == UINT64_C(30);
  t62 = l7;
  t63 = t62 == UINT64_C(1);
  t64 = t61 != t63;
  if (t64) goto b15; else goto b16;
b15: ;
  t65 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t66 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t65, (uintptr_t)t66);
  t67 = l0;
  t68 = necrosis_bootstrap_hold(necrosis_rt_display_int(t67));
  necrosis_rt_vec_push_bits(t65, (uintptr_t)t68);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[44]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 43,
      "\072\040\143\141\154\154\040\162\145\163\165\154\164\040\144\157\145\163\040\156\157\164\040\155\141\164\143\150\040\162\151\164"
      "\145\040\163\151\147\156\141\164\165\162\145"};
    t69 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t65, (uintptr_t)t69);
  t70 = necrosis_bootstrap_hold(necrosis_rt_format_join(t65));
  necrosis_rt_release(t65);
  necrosis_rt_panic(t70);
b16: ;
  t71 = l7;
  t72 = t71 == UINT64_C(8);
  if (t72) goto b17; else goto b18;
b17: ;
  t73 = l0;
  t74 = necrosis_bootstrap_rite_61(UINT64_C(3), UINT64_C(18446744073709551615), t73);
  necrosis_bootstrap_rite_123(t74, 0);
  goto b18;
b18: ;
  t75 = l1;
  if (t75) goto b19; else goto b26;
b19: ;
  t76 = l7;
  t77 = t76 == UINT64_C(8);
  if (t77) goto b24; else goto b20;
b20: ;
  t78 = l7;
  t79 = necrosis_bootstrap_signed_value(t78) > necrosis_bootstrap_signed_value(UINT64_C(6));
  if (t79) goto b21; else goto b22;
b21: ;
  t80 = l7;
  t81 = necrosis_bootstrap_rite_35(t80);
  t82 = t81 != UINT64_C(0);
  l10 = t82;
  goto b23;
b22: ;
  l10 = 0;
  goto b23;
b23: ;
  t83 = l10;
  l9 = t83;
  goto b25;
b24: ;
  l9 = 1;
  goto b25;
b25: ;
  t84 = l9;
  l8 = t84;
  goto b27;
b26: ;
  l8 = 0;
  goto b27;
b27: ;
  t85 = l8;
  if (t85) goto b28; else goto b37;
b28: ;
  t86 = l2;
  t87 = necrosis_bootstrap_rite_2(t86);
  t88 = t87 == UINT64_C(0);
  if (t88) goto b29; else goto b30;
b29: ;
  t89 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t90 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t89, (uintptr_t)t90);
  t91 = l0;
  t92 = necrosis_bootstrap_hold(necrosis_rt_display_int(t91));
  necrosis_rt_vec_push_bits(t89, (uintptr_t)t92);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[39]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 38,
      "\072\040\143\157\165\154\144\040\156\157\164\040\164\162\141\143\153\040\142\157\162\162\157\167\145\144\040\143\141\154\154\040"
      "\162\145\163\165\154\164"};
    t93 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t89, (uintptr_t)t93);
  t94 = necrosis_bootstrap_hold(necrosis_rt_format_join(t89));
  necrosis_rt_release(t89);
  necrosis_rt_panic(t94);
b30: ;
  t95 = l0;
  t96 = necrosis_bootstrap_rite_61(UINT64_C(3), UINT64_C(18446744073709551615), t95);
  l11 = t96;
  t97 = l3;
  l12 = UINT64_C(0);
  l13 = t97;
  goto b31;
b31: ;
  t98 = l12;
  t99 = l13;
  t100 = necrosis_bootstrap_signed_value(t98) < necrosis_bootstrap_signed_value(t99);
  if (t100) goto b32; else goto b36;
b32: ;
  t101 = l12;
  t102 = necrosis_bootstrap_rite_3(t101);
  t103 = t102 != UINT64_C(0);
  if (t103) goto b33; else goto b34;
b33: ;
  t104 = l12;
  t105 = t104 + UINT64_C(5);
  t106 = l0;
  t107 = necrosis_bootstrap_rite_74(t105, t106);
  l14 = t107;
  t108 = l11;
  t109 = l14;
  t110 = l7;
  t111 = t110 == UINT64_C(8);
  t112 = l12;
  t113 = t112 + UINT64_C(1);
  t114 = necrosis_bootstrap_rite_50(t113);
  t115 = t114 == UINT64_C(8);
  t116 = l0;
  necrosis_bootstrap_rite_130(t108, t109, t111, t115, t116);
  goto b34;
b34: ;
  goto b35;
b35: ;
  t117 = l12;
  t118 = t117 + UINT64_C(1);
  l12 = t118;
  goto b31;
b36: ;
  goto b37;
b37: ;
  t119 = l7;
  return t119;
}
static uint64_t necrosis_bootstrap_rite_68(uint64_t l0, uint64_t l1) {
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
  t0 = necrosis_bootstrap_rite_26();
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
  t9 = necrosis_bootstrap_rite_66(t8);
  l2 = t9;
  t10 = l0;
  t11 = necrosis_bootstrap_rite_67(UINT64_C(5), t10);
  l3 = t11;
  t12 = l0;
  t13 = necrosis_bootstrap_rite_67(UINT64_C(6), t12);
  l4 = t13;
  t14 = l0;
  t15 = necrosis_bootstrap_rite_67(UINT64_C(7), t14);
  l5 = t15;
  t16 = l2;
  t17 = l3;
  t18 = l4;
  t19 = l5;
  t20 = necrosis_bootstrap_rite_47(UINT64_C(0), UINT64_C(4), t16, t17, t18, t19);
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
  t30 = l0;
  t31 = necrosis_bootstrap_rite_61(UINT64_C(3), UINT64_C(18446744073709551615), t30);
  necrosis_bootstrap_rite_123(t31, 1);
  goto b6;
b6: ;
  t32 = l3;
  t33 = t32 == UINT64_C(8);
  if (t33) goto b7; else goto b35;
b7: ;
  t34 = necrosis_bootstrap_rite_46(UINT64_C(4));
  l6 = t34;
  t35 = l6;
  t36 = t35 == UINT64_C(1);
  if (t36) goto b8; else goto b9;
b8: ;
  t37 = l5;
  t38 = necrosis_bootstrap_signed_value(t37) > necrosis_bootstrap_signed_value(UINT64_C(6));
  l7 = t38;
  goto b10;
b9: ;
  l7 = 0;
  goto b10;
b10: ;
  t39 = l7;
  if (t39) goto b11; else goto b12;
b11: ;
  t40 = l5;
  t41 = necrosis_bootstrap_rite_35(t40);
  t42 = t41 != UINT64_C(0);
  l8 = t42;
  goto b13;
b12: ;
  l8 = 0;
  goto b13;
b13: ;
  t43 = l8;
  if (t43) goto b14; else goto b20;
b14: ;
  t44 = l0;
  t45 = necrosis_bootstrap_rite_74(UINT64_C(5), t44);
  l9 = t45;
  t46 = l9;
  t47 = l0;
  necrosis_bootstrap_rite_124(t46, t47);
  t48 = l1;
  if (t48) goto b15; else goto b19;
b15: ;
  t49 = l0;
  t50 = necrosis_bootstrap_rite_74(UINT64_C(7), t49);
  l10 = t50;
  t51 = necrosis_bootstrap_rite_29(UINT64_C(6), UINT64_C(18446744073709551615));
  t52 = t51 != UINT64_C(0);
  if (t52) goto b16; else goto b17;
b16: ;
  t53 = l9;
  t54 = l10;
  t55 = necrosis_bootstrap_rite_30();
  t56 = l0;
  necrosis_bootstrap_rite_127(t53, t54, t55, UINT64_C(0), t56);
  goto b18;
b17: ;
  t57 = l9;
  t58 = l10;
  t59 = l0;
  necrosis_bootstrap_rite_127(t57, t58, UINT64_C(0), UINT64_C(1), t59);
  goto b18;
b18: ;
  goto b19;
b19: ;
  goto b20;
b20: ;
  t60 = l1;
  if (t60) goto b21; else goto b22;
b21: ;
  t61 = l6;
  t62 = t61 == UINT64_C(2);
  l11 = t62;
  goto b23;
b22: ;
  l11 = 0;
  goto b23;
b23: ;
  t63 = l11;
  if (t63) goto b24; else goto b25;
b24: ;
  t64 = l2;
  t65 = necrosis_bootstrap_signed_value(t64) > necrosis_bootstrap_signed_value(UINT64_C(6));
  l12 = t65;
  goto b26;
b25: ;
  l12 = 0;
  goto b26;
b26: ;
  t66 = l12;
  if (t66) goto b27; else goto b28;
b27: ;
  t67 = l2;
  t68 = necrosis_bootstrap_rite_35(t67);
  t69 = t68 != UINT64_C(0);
  l13 = t69;
  goto b29;
b28: ;
  l13 = 0;
  goto b29;
b29: ;
  t70 = l13;
  if (t70) goto b30; else goto b34;
b30: ;
  t71 = l0;
  t72 = necrosis_bootstrap_rite_74(UINT64_C(5), t71);
  l14 = t72;
  t73 = l0;
  t74 = necrosis_bootstrap_rite_61(UINT64_C(3), UINT64_C(18446744073709551615), t73);
  l15 = t74;
  t75 = necrosis_bootstrap_rite_29(UINT64_C(6), UINT64_C(18446744073709551615));
  t76 = t75 != UINT64_C(0);
  if (t76) goto b31; else goto b32;
b31: ;
  t77 = l14;
  t78 = l15;
  t79 = necrosis_bootstrap_rite_30();
  t80 = l0;
  necrosis_bootstrap_rite_129(t77, t78, t79, UINT64_C(0), t80);
  goto b33;
b32: ;
  t81 = l14;
  t82 = l15;
  t83 = l0;
  necrosis_bootstrap_rite_129(t81, t82, UINT64_C(0), UINT64_C(1), t83);
  goto b33;
b33: ;
  goto b34;
b34: ;
  goto b35;
b35: ;
  t84 = l2;
  return t84;
}
static void necrosis_bootstrap_rite_91(uint64_t l0, uint64_t l1) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  t0 = l0;
  t1 = l0;
  t2 = necrosis_bootstrap_rite_87(t1);
  t3 = l1;
  necrosis_bootstrap_rite_90(t0, t2, t3);
  return;
}
extern void necrosis_bootstrap_import_86(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_borrow_add_origin");
static void necrosis_bootstrap_rite_86(uint64_t l0) {
  necrosis_bootstrap_import_86(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_87(int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_flow_count");
static uint64_t necrosis_bootstrap_rite_87(uint64_t l0) {
  return (uint64_t)necrosis_bootstrap_import_87(necrosis_bootstrap_signed_value(l0));
}
extern int64_t necrosis_bootstrap_import_88(int64_t, int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_flow_get");
static uint64_t necrosis_bootstrap_rite_88(uint64_t l0, uint64_t l1) {
  return (uint64_t)necrosis_bootstrap_import_88(necrosis_bootstrap_signed_value(l0), necrosis_bootstrap_signed_value(l1));
}
extern int64_t necrosis_bootstrap_import_89(int64_t, int64_t, int64_t) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_flow_put");
static uint64_t necrosis_bootstrap_rite_89(uint64_t l0, uint64_t l1, uint64_t l2) {
  return (uint64_t)necrosis_bootstrap_import_89(necrosis_bootstrap_signed_value(l0), necrosis_bootstrap_signed_value(l1), necrosis_bootstrap_signed_value(l2));
}
extern void necrosis_bootstrap_import_85(void) __asm__(NECROSIS_BOOTSTRAP_C_PREFIX "bootstrap_flow_reset");
static void necrosis_bootstrap_rite_85(void) {
  necrosis_bootstrap_import_85();
}
static void necrosis_bootstrap_rite_114(uint64_t l0, uint64_t l1) {
  uint64_t l2;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  t0 = necrosis_bootstrap_rite_87(UINT64_C(14));
  l2 = t0;
  t1 = l1;
  necrosis_bootstrap_rite_91(UINT64_C(14), t1);
  t2 = l0;
  t3 = necrosis_bootstrap_rite_88(UINT64_C(13), t2);
  necrosis_bootstrap_rite_91(UINT64_C(14), t3);
  t4 = l0;
  t5 = l2;
  necrosis_bootstrap_rite_90(UINT64_C(13), t4, t5);
  return;
}
static uint64_t necrosis_bootstrap_rite_121(uint64_t l0, uint64_t * l1) {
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
  uint64_t * t11;
  uint64_t t12;
  uint64_t t13;
  uint64_t * t14;
  uint64_t t15;
  uint64_t t16;
  uint64_t * t17;
  uint64_t t18;
  t0 = l0;
  t1 = t0 * UINT64_C(3);
  t2 = t1 + UINT64_C(2);
  l2 = t2;
  t3 = l2;
  t4 = necrosis_bootstrap_rite_88(UINT64_C(12), t3);
  l3 = t4;
  t5 = l3;
  t6 = necrosis_bootstrap_signed_value(t5) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t6) goto b1; else goto b2;
b1: ;
  t7 = l3;
  return t7;
b2: ;
  t8 = necrosis_bootstrap_rite_87(UINT64_C(13));
  l4 = t8;
  necrosis_bootstrap_rite_91(UINT64_C(13), UINT64_C(18446744073709551615));
  t9 = l2;
  t10 = l4;
  necrosis_bootstrap_rite_90(UINT64_C(12), t9, t10);
  t11 = l1;
  t12 = *t11;
  t13 = l0;
  necrosis_bootstrap_rite_90(UINT64_C(2), t12, t13);
  t14 = l1;
  t15 = *t14;
  t16 = t15 + UINT64_C(1);
  t17 = l1;
  *t17 = t16;
  t18 = l4;
  return t18;
}
static void necrosis_bootstrap_rite_109(void) {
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
  t1 = necrosis_bootstrap_rite_87(UINT64_C(1));
  t2 = necrosis_bootstrap_signed_value(t0) < necrosis_bootstrap_signed_value(t1);
  if (t2) goto b2; else goto b3;
b2: ;
  t3 = l0;
  t4 = t3 + UINT64_C(1);
  t5 = necrosis_bootstrap_rite_88(UINT64_C(1), t4);
  l1 = t5;
  t6 = l0;
  t7 = t6 + UINT64_C(3);
  t8 = l1;
  t9 = t8 * UINT64_C(4);
  t10 = t9 + UINT64_C(1);
  t11 = necrosis_bootstrap_rite_88(UINT64_C(0), t10);
  necrosis_bootstrap_rite_90(UINT64_C(1), t7, t11);
  t12 = l1;
  t13 = t12 * UINT64_C(4);
  t14 = t13 + UINT64_C(1);
  t15 = l0;
  necrosis_bootstrap_rite_90(UINT64_C(0), t14, t15);
  t16 = l0;
  t17 = t16 + UINT64_C(4);
  l0 = t17;
  goto b1;
b3: ;
  return;
}
static void necrosis_bootstrap_rite_107(uint64_t l0, uint64_t l1, uint64_t l2, uint64_t l3) {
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
  t0 = l2;
  t1 = t0 * UINT64_C(3);
  l4 = t1;
  t2 = l0;
  l5 = t2;
  l6 = UINT64_C(18446744073709551615);
  l7 = UINT64_C(0);
  l8 = UINT64_C(0);
  l9 = UINT64_C(0);
  l10 = UINT64_C(18446744073709551615);
  l11 = 0;
  goto b1;
b1: ;
  t3 = l5;
  t4 = necrosis_bootstrap_signed_value(t3) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t4) goto b2; else goto b17;
b2: ;
  t5 = l5;
  t6 = necrosis_bootstrap_rite_88(UINT64_C(7), t5);
  l12 = t6;
  t7 = l12;
  t8 = l6;
  t9 = t7 != t8;
  if (t9) goto b3; else goto b6;
b3: ;
  t10 = l7;
  t11 = t10 != UINT64_C(0);
  if (t11) goto b4; else goto b5;
b4: ;
  t12 = l8;
  t13 = t12 * UINT64_C(2);
  t14 = l6;
  necrosis_bootstrap_rite_90(UINT64_C(3), t13, t14);
  t15 = l8;
  t16 = t15 * UINT64_C(2);
  t17 = t16 + UINT64_C(1);
  t18 = l7;
  necrosis_bootstrap_rite_90(UINT64_C(3), t17, t18);
  t19 = l8;
  t20 = t19 + UINT64_C(1);
  l8 = t20;
  l7 = UINT64_C(0);
  goto b5;
b5: ;
  t21 = l12;
  l6 = t21;
  t22 = l6;
  t23 = t22 * UINT64_C(2);
  t24 = l4;
  necrosis_bootstrap_rite_90(UINT64_C(8), t23, t24);
  goto b6;
b6: ;
  t25 = l5;
  t26 = t25 + UINT64_C(1);
  t27 = necrosis_bootstrap_rite_88(UINT64_C(7), t26);
  l13 = t27;
  t28 = l13;
  t29 = t28 == UINT64_C(3);
  if (t29) goto b7; else goto b8;
b7: ;
  t30 = l5;
  t31 = t30 + UINT64_C(2);
  t32 = necrosis_bootstrap_rite_88(UINT64_C(7), t31);
  l7 = t32;
  goto b16;
b8: ;
  t33 = l13;
  t34 = t33 == UINT64_C(2);
  if (t34) goto b9; else goto b12;
b9: ;
  l11 = 1;
  t35 = l7;
  t36 = t35 != UINT64_C(0);
  if (t36) goto b10; else goto b11;
b10: ;
  t37 = l1;
  t38 = l7;
  necrosis_bootstrap_rite_105(t37, t38);
  goto b11;
b11: ;
  goto b13;
b12: ;
  t39 = l9;
  t40 = t39 + UINT64_C(1);
  l9 = t40;
  t41 = l6;
  l10 = t41;
  goto b13;
b13: ;
  l7 = UINT64_C(0);
  t42 = l6;
  t43 = t42 * UINT64_C(2);
  t44 = necrosis_bootstrap_rite_88(UINT64_C(8), t43);
  t45 = l4;
  t46 = t44 == t45;
  if (t46) goto b14; else goto b15;
b14: ;
  t47 = l6;
  t48 = t47 * UINT64_C(2);
  t49 = l4;
  t50 = l13;
  t51 = t49 + t50;
  necrosis_bootstrap_rite_90(UINT64_C(8), t48, t51);
  goto b15;
b15: ;
  goto b16;
b16: ;
  t52 = l5;
  t53 = t52 + UINT64_C(3);
  t54 = necrosis_bootstrap_rite_88(UINT64_C(7), t53);
  l5 = t54;
  goto b1;
b17: ;
  t55 = l11;
  t56 = !t55;
  if (t56) goto b18; else goto b19;
b18: ;
  t57 = l3;
  l14 = t57;
  goto b20;
b19: ;
  l14 = 0;
  goto b20;
b20: ;
  t58 = l14;
  if (t58) goto b21; else goto b22;
b21: ;
  return;
b22: ;
  t59 = l11;
  if (t59) goto b24; else goto b23;
b23: ;
  t60 = l9;
  t61 = t60 != UINT64_C(1);
  l15 = t61;
  goto b25;
b24: ;
  l15 = 1;
  goto b25;
b25: ;
  t62 = l15;
  if (t62) goto b26; else goto b27;
b26: ;
  l10 = UINT64_C(18446744073709551615);
  goto b27;
b27: ;
  t63 = l7;
  t64 = t63 != UINT64_C(0);
  if (t64) goto b28; else goto b29;
b28: ;
  t65 = l1;
  t66 = l2;
  t67 = l6;
  t68 = l7;
  t69 = l3;
  t70 = l10;
  necrosis_bootstrap_rite_106(t65, t66, t67, t68, t69, t70);
  goto b29;
b29: ;
  t71 = l8;
  l16 = UINT64_C(0);
  l17 = t71;
  goto b30;
b30: ;
  t72 = l16;
  t73 = l17;
  t74 = necrosis_bootstrap_signed_value(t72) < necrosis_bootstrap_signed_value(t73);
  if (t74) goto b31; else goto b33;
b31: ;
  t75 = l1;
  t76 = l2;
  t77 = l16;
  t78 = t77 * UINT64_C(2);
  t79 = necrosis_bootstrap_rite_88(UINT64_C(3), t78);
  t80 = l16;
  t81 = t80 * UINT64_C(2);
  t82 = t81 + UINT64_C(1);
  t83 = necrosis_bootstrap_rite_88(UINT64_C(3), t82);
  t84 = l3;
  t85 = l10;
  necrosis_bootstrap_rite_106(t75, t76, t79, t83, t84, t85);
  goto b32;
b32: ;
  t86 = l16;
  t87 = t86 + UINT64_C(1);
  l16 = t87;
  goto b30;
b33: ;
  return;
}
static void necrosis_bootstrap_rite_106(uint64_t l0, uint64_t l1, uint64_t l2, uint64_t l3, uint64_t l4, uint64_t l5) {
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
  if (t1) goto b1; else goto b10;
b1: ;
  t2 = l2;
  t3 = t2 * UINT64_C(4);
  t4 = t3 + UINT64_C(2);
  t5 = necrosis_bootstrap_rite_88(UINT64_C(0), t4);
  l6 = t5;
  t6 = l2;
  t7 = l5;
  t8 = t6 == t7;
  if (t8) goto b3; else goto b2;
b2: ;
  t9 = l6;
  t10 = l5;
  t11 = t10 * UINT64_C(4);
  t12 = t11 + UINT64_C(2);
  t13 = necrosis_bootstrap_rite_88(UINT64_C(0), t12);
  t14 = necrosis_bootstrap_signed_value(t9) < necrosis_bootstrap_signed_value(t13);
  l7 = t14;
  goto b4;
b3: ;
  l7 = 1;
  goto b4;
b4: ;
  t15 = l7;
  if (t15) goto b6; else goto b5;
b5: ;
  t16 = l6;
  t17 = l5;
  t18 = t17 * UINT64_C(4);
  t19 = t18 + UINT64_C(3);
  t20 = necrosis_bootstrap_rite_88(UINT64_C(0), t19);
  t21 = necrosis_bootstrap_signed_value(t16) >= necrosis_bootstrap_signed_value(t20);
  l8 = t21;
  goto b7;
b6: ;
  l8 = 1;
  goto b7;
b7: ;
  t22 = l8;
  if (t22) goto b8; else goto b9;
b8: ;
  t23 = l0;
  t24 = l3;
  necrosis_bootstrap_rite_105(t23, t24);
  goto b9;
b9: ;
  return;
b10: ;
  t25 = l2;
  t26 = t25 * UINT64_C(2);
  t27 = t26 + UINT64_C(1);
  t28 = necrosis_bootstrap_rite_88(UINT64_C(8), t27);
  t29 = l1;
  t30 = t28 == t29;
  if (t30) goto b11; else goto b12;
b11: ;
  return;
b12: ;
  l9 = UINT64_C(1);
  t31 = l2;
  necrosis_bootstrap_rite_90(UINT64_C(2), UINT64_C(0), t31);
  t32 = l2;
  t33 = t32 * UINT64_C(2);
  t34 = t33 + UINT64_C(1);
  t35 = l1;
  necrosis_bootstrap_rite_90(UINT64_C(8), t34, t35);
  goto b13;
b13: ;
  t36 = l9;
  t37 = necrosis_bootstrap_signed_value(t36) > necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t37) goto b14; else goto b32;
b14: ;
  t38 = l9;
  t39 = t38 - UINT64_C(1);
  l9 = t39;
  t40 = l9;
  t41 = necrosis_bootstrap_rite_88(UINT64_C(2), t40);
  l10 = t41;
  t42 = l10;
  t43 = t42 == UINT64_C(0);
  if (t43) goto b15; else goto b16;
b15: ;
  t44 = l4;
  t45 = !t44;
  l11 = t45;
  goto b17;
b16: ;
  l11 = 0;
  goto b17;
b17: ;
  t46 = l11;
  if (t46) goto b18; else goto b19;
b18: ;
  t47 = l0;
  t48 = l3;
  necrosis_bootstrap_rite_105(t47, t48);
  goto b19;
b19: ;
  t49 = l10;
  t50 = t49 * UINT64_C(4);
  t51 = t50 + UINT64_C(1);
  t52 = necrosis_bootstrap_rite_88(UINT64_C(0), t51);
  l12 = t52;
  goto b20;
b20: ;
  t53 = l12;
  t54 = necrosis_bootstrap_signed_value(t53) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t54) goto b21; else goto b31;
b21: ;
  t55 = l12;
  t56 = necrosis_bootstrap_rite_88(UINT64_C(1), t55);
  l13 = t56;
  l14 = UINT64_C(0);
  t57 = l13;
  t58 = t57 * UINT64_C(2);
  t59 = necrosis_bootstrap_rite_88(UINT64_C(8), t58);
  l15 = t59;
  t60 = l15;
  t61 = necrosis_rt_div_wrapping(t60, UINT64_C(3));
  t62 = l1;
  t63 = t61 == t62;
  if (t63) goto b22; else goto b23;
b22: ;
  t64 = l15;
  t65 = necrosis_rt_rem(t64, UINT64_C(3));
  l14 = t65;
  goto b23;
b23: ;
  t66 = l14;
  t67 = t66 == UINT64_C(2);
  if (t67) goto b24; else goto b25;
b24: ;
  t68 = l0;
  t69 = l3;
  necrosis_bootstrap_rite_105(t68, t69);
  goto b25;
b25: ;
  t70 = l14;
  t71 = t70 == UINT64_C(0);
  if (t71) goto b26; else goto b27;
b26: ;
  t72 = l13;
  t73 = t72 * UINT64_C(2);
  t74 = t73 + UINT64_C(1);
  t75 = necrosis_bootstrap_rite_88(UINT64_C(8), t74);
  t76 = l1;
  t77 = t75 != t76;
  l16 = t77;
  goto b28;
b27: ;
  l16 = 0;
  goto b28;
b28: ;
  t78 = l16;
  if (t78) goto b29; else goto b30;
b29: ;
  t79 = l13;
  t80 = t79 * UINT64_C(2);
  t81 = t80 + UINT64_C(1);
  t82 = l1;
  necrosis_bootstrap_rite_90(UINT64_C(8), t81, t82);
  t83 = l9;
  t84 = l13;
  necrosis_bootstrap_rite_90(UINT64_C(2), t83, t84);
  t85 = l9;
  t86 = t85 + UINT64_C(1);
  l9 = t86;
  goto b30;
b30: ;
  t87 = l12;
  t88 = t87 + UINT64_C(3);
  t89 = necrosis_bootstrap_rite_88(UINT64_C(1), t88);
  l12 = t89;
  goto b20;
b31: ;
  goto b13;
b32: ;
  return;
}
static void necrosis_bootstrap_rite_101(uint64_t l0) {
  uint64_t t0;
  t0 = l0;
  necrosis_bootstrap_rite_98(UINT64_C(6), t0, UINT64_C(2), UINT64_C(0));
  return;
}
static void necrosis_bootstrap_rite_104(uint64_t l0, uint64_t l1, uint64_t l2) {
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
  if (t0) goto b1; else goto b7;
b1: ;
  t1 = l0;
  t2 = necrosis_bootstrap_rite_88(UINT64_C(9), t1);
  l3 = t2;
  t3 = l3;
  t4 = t3 + UINT64_C(1);
  t5 = necrosis_bootstrap_rite_88(UINT64_C(7), t4);
  t6 = t5 == UINT64_C(2);
  if (t6) goto b2; else goto b3;
b2: ;
  t7 = l3;
  t8 = t7 + UINT64_C(2);
  t9 = necrosis_bootstrap_rite_88(UINT64_C(7), t8);
  t10 = l1;
  t11 = t9 == t10;
  l4 = t11;
  goto b4;
b3: ;
  l4 = 0;
  goto b4;
b4: ;
  t12 = l4;
  if (t12) goto b5; else goto b6;
b5: ;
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
b6: ;
  goto b7;
b7: ;
  t19 = l0;
  t20 = l1;
  necrosis_bootstrap_rite_98(UINT64_C(9), t19, UINT64_C(2), t20);
  return;
}
static void necrosis_bootstrap_rite_122(uint64_t l0, uint64_t l1, uint64_t l2) {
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
  uint64_t * t12;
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
  uint64_t * t91;
  uint64_t t92;
  uint64_t t93;
  uint64_t t94;
  uint64_t t95;
  uint64_t t96;
  uint64_t t97;
  t0 = l0;
  l3 = t0;
  l4 = UINT64_C(18446744073709551615);
  l5 = UINT64_C(18446744073709551615);
  l6 = UINT64_C(0);
  goto b1;
b1: ;
  t1 = l3;
  t2 = necrosis_bootstrap_signed_value(t1) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t2) goto b2; else goto b17;
b2: ;
  t3 = l3;
  t4 = necrosis_bootstrap_rite_88(UINT64_C(11), t3);
  l7 = t4;
  t5 = l7;
  t6 = l4;
  t7 = t5 != t6;
  if (t7) goto b3; else goto b6;
b3: ;
  t8 = l5;
  t9 = necrosis_bootstrap_signed_value(t8) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t9) goto b4; else goto b5;
b4: ;
  t10 = l5;
  t11 = l4;
  t12 = &l6;
  t13 = necrosis_bootstrap_rite_121(t11, t12);
  necrosis_bootstrap_rite_114(t10, t13);
  l5 = UINT64_C(18446744073709551615);
  goto b5;
b5: ;
  t14 = l7;
  l4 = t14;
  t15 = l4;
  t16 = l1;
  t17 = t16 + UINT64_C(1);
  necrosis_bootstrap_rite_120(t15, t17);
  goto b6;
b6: ;
  t18 = l3;
  t19 = t18 + UINT64_C(1);
  t20 = necrosis_bootstrap_rite_88(UINT64_C(11), t19);
  l8 = t20;
  t21 = l8;
  t22 = necrosis_bootstrap_signed_value(t21) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t22) goto b7; else goto b11;
b7: ;
  t23 = l5;
  t24 = necrosis_bootstrap_signed_value(t23) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t24) goto b8; else goto b9;
b8: ;
  t25 = l8;
  t26 = t25 + UINT64_C(1);
  l5 = t26;
  goto b10;
b9: ;
  t27 = l8;
  t28 = t27 + UINT64_C(1);
  t29 = l5;
  necrosis_bootstrap_rite_114(t28, t29);
  goto b10;
b10: ;
  goto b16;
b11: ;
  t30 = l8;
  t31 = UINT64_C(0) - t30;
  l9 = t31;
  t32 = l4;
  t33 = t32 * UINT64_C(3);
  t34 = t33 + UINT64_C(1);
  t35 = necrosis_bootstrap_rite_88(UINT64_C(12), t34);
  t36 = necrosis_bootstrap_signed_value(t35) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t36) goto b12; else goto b13;
b12: ;
  t37 = l4;
  t38 = t37 * UINT64_C(3);
  t39 = t38 + UINT64_C(1);
  t40 = l9;
  necrosis_bootstrap_rite_90(UINT64_C(12), t39, t40);
  goto b13;
b13: ;
  t41 = l5;
  t42 = necrosis_bootstrap_signed_value(t41) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t42) goto b14; else goto b15;
b14: ;
  t43 = l5;
  t44 = l9;
  necrosis_bootstrap_rite_114(t43, t44);
  l5 = UINT64_C(18446744073709551615);
  goto b15;
b15: ;
  goto b16;
b16: ;
  t45 = l3;
  t46 = t45 + UINT64_C(2);
  t47 = necrosis_bootstrap_rite_88(UINT64_C(11), t46);
  l3 = t47;
  goto b1;
b17: ;
  t48 = l5;
  t49 = necrosis_bootstrap_signed_value(t48) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t49) goto b18; else goto b19;
b18: ;
  t50 = l5;
  t51 = l4;
  t52 = &l6;
  t53 = necrosis_bootstrap_rite_121(t51, t52);
  necrosis_bootstrap_rite_114(t50, t53);
  goto b19;
b19: ;
  goto b20;
b20: ;
  t54 = l6;
  t55 = necrosis_bootstrap_signed_value(t54) > necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t55) goto b21; else goto b32;
b21: ;
  t56 = l6;
  t57 = t56 - UINT64_C(1);
  l6 = t57;
  t58 = l6;
  t59 = necrosis_bootstrap_rite_88(UINT64_C(2), t58);
  l10 = t59;
  t60 = l10;
  t61 = t60 * UINT64_C(3);
  t62 = t61 + UINT64_C(2);
  t63 = necrosis_bootstrap_rite_88(UINT64_C(12), t62);
  l11 = t63;
  t64 = l10;
  t65 = t64 == UINT64_C(0);
  if (t65) goto b22; else goto b23;
b22: ;
  t66 = l1;
  t67 = l2;
  t68 = necrosis_bootstrap_signed_value(t66) < necrosis_bootstrap_signed_value(t67);
  l12 = t68;
  goto b24;
b23: ;
  l12 = 0;
  goto b24;
b24: ;
  t69 = l12;
  if (t69) goto b25; else goto b26;
b25: ;
  t70 = l11;
  t71 = l1;
  t72 = UINT64_C(18446744073709551615) - t71;
  necrosis_bootstrap_rite_114(t70, t72);
  goto b26;
b26: ;
  t73 = l10;
  t74 = t73 * UINT64_C(4);
  t75 = t74 + UINT64_C(1);
  t76 = necrosis_bootstrap_rite_88(UINT64_C(0), t75);
  l13 = t76;
  goto b27;
b27: ;
  t77 = l13;
  t78 = necrosis_bootstrap_signed_value(t77) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t78) goto b28; else goto b31;
b28: ;
  t79 = l13;
  t80 = necrosis_bootstrap_rite_88(UINT64_C(1), t79);
  l14 = t80;
  t81 = l14;
  t82 = l1;
  t83 = t82 + UINT64_C(1);
  necrosis_bootstrap_rite_120(t81, t83);
  t84 = l14;
  t85 = t84 * UINT64_C(3);
  t86 = t85 + UINT64_C(1);
  t87 = necrosis_bootstrap_rite_88(UINT64_C(12), t86);
  l15 = t87;
  t88 = l15;
  t89 = necrosis_bootstrap_signed_value(t88) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t89) goto b29; else goto b30;
b29: ;
  t90 = l14;
  t91 = &l6;
  t92 = necrosis_bootstrap_rite_121(t90, t91);
  l15 = t92;
  goto b30;
b30: ;
  t93 = l11;
  t94 = l15;
  necrosis_bootstrap_rite_114(t93, t94);
  t95 = l13;
  t96 = t95 + UINT64_C(3);
  t97 = necrosis_bootstrap_rite_88(UINT64_C(1), t96);
  l13 = t97;
  goto b27;
b31: ;
  goto b20;
b32: ;
  return;
}
static void necrosis_bootstrap_rite_134(uint64_t l0, uint64_t l1, uint64_t * l2) {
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
  t2 = necrosis_bootstrap_rite_88(UINT64_C(20), t1);
  l3 = t2;
  t3 = l1;
  t4 = t3 + UINT64_C(5);
  t5 = necrosis_bootstrap_rite_88(UINT64_C(20), t4);
  l4 = t5;
  t6 = l1;
  t7 = t6 + UINT64_C(1);
  t8 = necrosis_bootstrap_rite_88(UINT64_C(20), t7);
  l5 = t8;
  t9 = l0;
  t10 = necrosis_bootstrap_rite_88(UINT64_C(23), t9);
  l6 = t10;
  goto b1;
b1: ;
  t11 = l6;
  t12 = necrosis_bootstrap_signed_value(t11) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t12) goto b2; else goto b20;
b2: ;
  t13 = l6;
  t14 = necrosis_bootstrap_rite_88(UINT64_C(24), t13);
  l7 = t14;
  t15 = l1;
  t16 = t15 + UINT64_C(3);
  t17 = necrosis_bootstrap_rite_88(UINT64_C(20), t16);
  t18 = t17 != UINT64_C(0);
  if (t18) goto b4; else goto b3;
b3: ;
  t19 = l7;
  t20 = t19 + UINT64_C(3);
  t21 = necrosis_bootstrap_rite_88(UINT64_C(19), t20);
  t22 = t21 != UINT64_C(0);
  l8 = t22;
  goto b5;
b4: ;
  l8 = 1;
  goto b5;
b5: ;
  t23 = l8;
  if (t23) goto b7; else goto b6;
b6: ;
  t24 = l1;
  t25 = t24 + UINT64_C(2);
  t26 = necrosis_bootstrap_rite_88(UINT64_C(20), t25);
  t27 = l7;
  t28 = t27 + UINT64_C(2);
  t29 = necrosis_bootstrap_rite_88(UINT64_C(19), t28);
  t30 = t26 == t29;
  l9 = t30;
  goto b8;
b7: ;
  l9 = 1;
  goto b8;
b8: ;
  t31 = l9;
  if (t31) goto b9; else goto b19;
b9: ;
  t32 = l7;
  t33 = t32 + UINT64_C(4);
  t34 = necrosis_bootstrap_rite_88(UINT64_C(19), t33);
  l10 = t34;
  t35 = l10;
  t36 = l3;
  t37 = t35 == t36;
  if (t37) goto b10; else goto b11;
b10: ;
  t38 = l7;
  t39 = t38 + UINT64_C(5);
  t40 = necrosis_bootstrap_rite_88(UINT64_C(19), t39);
  t41 = l4;
  t42 = necrosis_bootstrap_signed_value(t40) < necrosis_bootstrap_signed_value(t41);
  l11 = t42;
  goto b12;
b11: ;
  l11 = 0;
  goto b12;
b12: ;
  t43 = l11;
  l12 = t43;
  t44 = l12;
  t45 = !t44;
  if (t45) goto b13; else goto b16;
b13: ;
  t46 = l2;
  t47 = *t46;
  t48 = !t47;
  if (t48) goto b14; else goto b15;
b14: ;
  t49 = l3;
  t50 = l1;
  t51 = t50 + UINT64_C(1);
  necrosis_bootstrap_rite_133(t49, t51);
  t52 = l2;
  *t52 = 1;
  goto b15;
b15: ;
  t53 = l10;
  t54 = necrosis_bootstrap_rite_88(UINT64_C(22), t53);
  t55 = l1;
  t56 = t55 + UINT64_C(1);
  t57 = t54 == t56;
  l12 = t57;
  goto b16;
b16: ;
  t58 = l12;
  if (t58) goto b17; else goto b18;
b17: ;
  t59 = l5;
  t60 = l7;
  t61 = t60 + UINT64_C(1);
  t62 = necrosis_bootstrap_rite_88(UINT64_C(19), t61);
  necrosis_bootstrap_rite_114(t59, t62);
  goto b18;
b18: ;
  goto b19;
b19: ;
  t63 = l6;
  t64 = t63 + UINT64_C(1);
  t65 = necrosis_bootstrap_rite_88(UINT64_C(24), t64);
  l6 = t65;
  goto b1;
b20: ;
  return;
}
static void necrosis_bootstrap_rite_136(void) {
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
  uint64_t l16;
  uint64_t l17;
  uint64_t l18;
  uint64_t l19;
  uint64_t l20;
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
  uint64_t t90;
  uint64_t t91;
  uint64_t t92;
  t0 = necrosis_bootstrap_rite_87(UINT64_C(19));
  l0 = t0;
  t1 = necrosis_bootstrap_rite_87(UINT64_C(20));
  l1 = t1;
  t2 = l1;
  t3 = t2 == UINT64_C(0);
  if (t3) goto b1; else goto b2;
b1: ;
  return;
b2: ;
  t4 = necrosis_bootstrap_rite_87(UINT64_C(26));
  t5 = necrosis_rt_div_wrapping(t4, UINT64_C(2));
  l2 = UINT64_C(0);
  l3 = t5;
  goto b3;
b3: ;
  t6 = l2;
  t7 = l3;
  t8 = necrosis_bootstrap_signed_value(t6) < necrosis_bootstrap_signed_value(t7);
  if (t8) goto b4; else goto b6;
b4: ;
  t9 = l2;
  t10 = t9 * UINT64_C(2);
  t11 = necrosis_bootstrap_rite_88(UINT64_C(26), t10);
  l4 = t11;
  t12 = l2;
  t13 = t12 * UINT64_C(2);
  t14 = t13 + UINT64_C(1);
  t15 = necrosis_bootstrap_rite_88(UINT64_C(26), t14);
  l5 = t15;
  t16 = l4;
  t17 = necrosis_bootstrap_rite_131(t16);
  t18 = l5;
  necrosis_bootstrap_rite_114(t17, t18);
  goto b5;
b5: ;
  t19 = l2;
  t20 = t19 + UINT64_C(1);
  l2 = t20;
  goto b3;
b6: ;
  t21 = l1;
  t22 = necrosis_rt_div_wrapping(t21, UINT64_C(6));
  l6 = UINT64_C(0);
  l7 = t22;
  goto b7;
b7: ;
  t23 = l6;
  t24 = l7;
  t25 = necrosis_bootstrap_signed_value(t23) < necrosis_bootstrap_signed_value(t24);
  if (t25) goto b8; else goto b15;
b8: ;
  t26 = l6;
  t27 = t26 * UINT64_C(6);
  l8 = t27;
  t28 = l8;
  t29 = t28 + UINT64_C(1);
  t30 = necrosis_bootstrap_rite_88(UINT64_C(20), t29);
  l9 = t30;
  t31 = l9;
  t32 = necrosis_bootstrap_signed_value(t31) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t32) goto b9; else goto b10;
b9: ;
  t33 = l8;
  t34 = t33 + UINT64_C(1);
  t35 = l9;
  t36 = UINT64_C(0) - t35;
  t37 = necrosis_bootstrap_rite_131(t36);
  necrosis_bootstrap_rite_90(UINT64_C(20), t34, t37);
  goto b13;
b10: ;
  t38 = l9;
  t39 = t38 == UINT64_C(0);
  if (t39) goto b11; else goto b12;
b11: ;
  t40 = necrosis_bootstrap_rite_87(UINT64_C(13));
  l10 = t40;
  necrosis_bootstrap_rite_91(UINT64_C(13), UINT64_C(18446744073709551615));
  t41 = l8;
  t42 = t41 + UINT64_C(1);
  t43 = l10;
  necrosis_bootstrap_rite_90(UINT64_C(20), t42, t43);
  t44 = l10;
  necrosis_bootstrap_rite_91(UINT64_C(15), t44);
  t45 = l8;
  t46 = t45 + UINT64_C(5);
  t47 = necrosis_bootstrap_rite_88(UINT64_C(20), t46);
  necrosis_bootstrap_rite_91(UINT64_C(15), t47);
  goto b12;
b12: ;
  goto b13;
b13: ;
  goto b14;
b14: ;
  t48 = l6;
  t49 = t48 + UINT64_C(1);
  l6 = t49;
  goto b7;
b15: ;
  t50 = necrosis_bootstrap_rite_87(UINT64_C(13));
  l11 = UINT64_C(0);
  l12 = t50;
  goto b16;
b16: ;
  t51 = l11;
  t52 = l12;
  t53 = necrosis_bootstrap_signed_value(t51) < necrosis_bootstrap_signed_value(t52);
  if (t53) goto b17; else goto b19;
b17: ;
  necrosis_bootstrap_rite_91(UINT64_C(21), UINT64_C(0));
  necrosis_bootstrap_rite_91(UINT64_C(23), UINT64_C(18446744073709551615));
  goto b18;
b18: ;
  t54 = l11;
  t55 = t54 + UINT64_C(1);
  l11 = t55;
  goto b16;
b19: ;
  t56 = necrosis_bootstrap_rite_87(UINT64_C(0));
  t57 = necrosis_rt_div_wrapping(t56, UINT64_C(4));
  l13 = UINT64_C(0);
  l14 = t57;
  goto b20;
b20: ;
  t58 = l13;
  t59 = l14;
  t60 = necrosis_bootstrap_signed_value(t58) < necrosis_bootstrap_signed_value(t59);
  if (t60) goto b21; else goto b23;
b21: ;
  necrosis_bootstrap_rite_91(UINT64_C(22), UINT64_C(0));
  goto b22;
b22: ;
  t61 = l13;
  t62 = t61 + UINT64_C(1);
  l13 = t62;
  goto b20;
b23: ;
  t63 = l0;
  t64 = necrosis_rt_div_wrapping(t63, UINT64_C(6));
  l15 = UINT64_C(0);
  l16 = t64;
  goto b24;
b24: ;
  t65 = l15;
  t66 = l16;
  t67 = necrosis_bootstrap_signed_value(t65) < necrosis_bootstrap_signed_value(t66);
  if (t67) goto b25; else goto b27;
b25: ;
  t68 = l15;
  t69 = t68 * UINT64_C(6);
  l17 = t69;
  t70 = l17;
  t71 = necrosis_bootstrap_rite_88(UINT64_C(19), t70);
  t72 = l17;
  t73 = l17;
  t74 = t73 + UINT64_C(1);
  necrosis_bootstrap_rite_135(t71, t72, t74, 1);
  goto b26;
b26: ;
  t75 = l15;
  t76 = t75 + UINT64_C(1);
  l15 = t76;
  goto b24;
b27: ;
  t77 = l1;
  t78 = necrosis_rt_div_wrapping(t77, UINT64_C(6));
  l18 = UINT64_C(0);
  l19 = t78;
  goto b28;
b28: ;
  t79 = l18;
  t80 = l19;
  t81 = necrosis_bootstrap_signed_value(t79) < necrosis_bootstrap_signed_value(t80);
  if (t81) goto b29; else goto b31;
b29: ;
  t82 = l18;
  t83 = t82 * UINT64_C(6);
  l20 = t83;
  t84 = l20;
  t85 = necrosis_bootstrap_rite_88(UINT64_C(20), t84);
  t86 = l20;
  t87 = l0;
  t88 = l20;
  t89 = t87 + t88;
  t90 = t89 + UINT64_C(1);
  necrosis_bootstrap_rite_135(t85, t86, t90, 0);
  goto b30;
b30: ;
  t91 = l18;
  t92 = t91 + UINT64_C(1);
  l18 = t92;
  goto b28;
b31: ;
  return;
}
static uint64_t necrosis_bootstrap_rite_94(void) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  t0 = necrosis_bootstrap_rite_87(UINT64_C(0));
  t1 = necrosis_rt_div_wrapping(t0, UINT64_C(4));
  t2 = t1 - UINT64_C(1);
  return t2;
}
static void necrosis_bootstrap_rite_112(void) {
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
  necrosis_bootstrap_rite_90(UINT64_C(0), UINT64_C(3), UINT64_C(0));
  l0 = 1;
  goto b1;
b1: ;
  t0 = l0;
  if (t0) goto b2; else goto b19;
b2: ;
  l0 = 0;
  t1 = necrosis_bootstrap_rite_87(UINT64_C(3));
  t2 = t1 - UINT64_C(2);
  l1 = t2;
  goto b3;
b3: ;
  t3 = l1;
  t4 = necrosis_bootstrap_signed_value(t3) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t4) goto b4; else goto b18;
b4: ;
  t5 = l1;
  t6 = necrosis_bootstrap_rite_88(UINT64_C(3), t5);
  l2 = t6;
  t7 = l2;
  t8 = t7 * UINT64_C(4);
  t9 = t8 + UINT64_C(1);
  t10 = necrosis_bootstrap_rite_88(UINT64_C(0), t9);
  l3 = t10;
  l4 = UINT64_C(18446744073709551615);
  goto b5;
b5: ;
  t11 = l3;
  t12 = necrosis_bootstrap_signed_value(t11) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t12) goto b6; else goto b12;
b6: ;
  t13 = l3;
  t14 = necrosis_bootstrap_rite_88(UINT64_C(1), t13);
  l5 = t14;
  t15 = l5;
  t16 = t15 * UINT64_C(4);
  t17 = t16 + UINT64_C(3);
  t18 = necrosis_bootstrap_rite_88(UINT64_C(0), t17);
  t19 = necrosis_bootstrap_signed_value(t18) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t19) goto b7; else goto b11;
b7: ;
  t20 = l4;
  t21 = necrosis_bootstrap_signed_value(t20) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t21) goto b8; else goto b9;
b8: ;
  t22 = l5;
  l4 = t22;
  goto b10;
b9: ;
  t23 = l4;
  t24 = l5;
  t25 = necrosis_bootstrap_rite_111(t23, t24);
  l4 = t25;
  goto b10;
b10: ;
  goto b11;
b11: ;
  t26 = l3;
  t27 = t26 + UINT64_C(3);
  t28 = necrosis_bootstrap_rite_88(UINT64_C(1), t27);
  l3 = t28;
  goto b5;
b12: ;
  t29 = l4;
  t30 = necrosis_bootstrap_signed_value(t29) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t30) goto b13; else goto b14;
b13: ;
  t31 = l4;
  t32 = l2;
  t33 = t32 * UINT64_C(4);
  t34 = t33 + UINT64_C(3);
  t35 = necrosis_bootstrap_rite_88(UINT64_C(0), t34);
  t36 = t31 != t35;
  l6 = t36;
  goto b15;
b14: ;
  l6 = 0;
  goto b15;
b15: ;
  t37 = l6;
  if (t37) goto b16; else goto b17;
b16: ;
  t38 = l2;
  t39 = t38 * UINT64_C(4);
  t40 = t39 + UINT64_C(3);
  t41 = l4;
  necrosis_bootstrap_rite_90(UINT64_C(0), t40, t41);
  l0 = 1;
  goto b17;
b17: ;
  t42 = l1;
  t43 = t42 - UINT64_C(1);
  l1 = t43;
  goto b3;
b18: ;
  goto b1;
b19: ;
  return;
}
static void necrosis_bootstrap_rite_115(uint64_t l0) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  goto b1;
b1: ;
  t0 = necrosis_bootstrap_rite_87(UINT64_C(13));
  t1 = l0;
  t2 = necrosis_bootstrap_signed_value(t0) <= necrosis_bootstrap_signed_value(t1);
  if (t2) goto b2; else goto b3;
b2: ;
  necrosis_bootstrap_rite_91(UINT64_C(13), UINT64_C(18446744073709551615));
  goto b1;
b3: ;
  return;
}
static void necrosis_bootstrap_rite_128(uint64_t l0, uint64_t l1, uint64_t l2, uint64_t l3, uint64_t l4) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  t0 = l0;
  necrosis_bootstrap_rite_115(t0);
  t1 = l0;
  necrosis_bootstrap_rite_91(UINT64_C(20), t1);
  t2 = l1;
  necrosis_bootstrap_rite_91(UINT64_C(20), t2);
  t3 = l2;
  necrosis_bootstrap_rite_91(UINT64_C(20), t3);
  t4 = l3;
  necrosis_bootstrap_rite_91(UINT64_C(20), t4);
  t5 = necrosis_bootstrap_rite_94();
  necrosis_bootstrap_rite_91(UINT64_C(20), t5);
  t6 = l4;
  necrosis_bootstrap_rite_91(UINT64_C(20), t6);
  return;
}
static void necrosis_bootstrap_rite_133(uint64_t l0, uint64_t l1) {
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
  l2 = UINT64_C(0);
  t0 = l0;
  l3 = t0;
  goto b1;
b1: ;
  t1 = l3;
  t2 = necrosis_bootstrap_signed_value(t1) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t2) goto b2; else goto b10;
b2: ;
  t3 = l3;
  t4 = t3 * UINT64_C(4);
  t5 = t4 + UINT64_C(1);
  t6 = necrosis_bootstrap_rite_88(UINT64_C(0), t5);
  l4 = t6;
  goto b3;
b3: ;
  t7 = l4;
  t8 = necrosis_bootstrap_signed_value(t7) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t8) goto b4; else goto b7;
b4: ;
  t9 = l4;
  t10 = necrosis_bootstrap_rite_88(UINT64_C(1), t9);
  l5 = t10;
  t11 = l5;
  t12 = necrosis_bootstrap_rite_88(UINT64_C(22), t11);
  t13 = l1;
  t14 = t12 != t13;
  if (t14) goto b5; else goto b6;
b5: ;
  t15 = l5;
  t16 = l1;
  necrosis_bootstrap_rite_90(UINT64_C(22), t15, t16);
  t17 = l2;
  t18 = l5;
  necrosis_bootstrap_rite_90(UINT64_C(3), t17, t18);
  t19 = l2;
  t20 = t19 + UINT64_C(1);
  l2 = t20;
  goto b6;
b6: ;
  t21 = l4;
  t22 = t21 + UINT64_C(3);
  t23 = necrosis_bootstrap_rite_88(UINT64_C(1), t22);
  l4 = t23;
  goto b3;
b7: ;
  l3 = UINT64_C(18446744073709551615);
  t24 = l2;
  t25 = necrosis_bootstrap_signed_value(t24) > necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t25) goto b8; else goto b9;
b8: ;
  t26 = l2;
  t27 = t26 - UINT64_C(1);
  l2 = t27;
  t28 = l2;
  t29 = necrosis_bootstrap_rite_88(UINT64_C(3), t28);
  l3 = t29;
  goto b9;
b9: ;
  goto b1;
b10: ;
  return;
}
static void necrosis_bootstrap_rite_100(uint64_t l0) {
  uint64_t t0;
  t0 = l0;
  necrosis_bootstrap_rite_98(UINT64_C(6), t0, UINT64_C(1), UINT64_C(0));
  return;
}
static void necrosis_bootstrap_rite_103(uint64_t l0) {
  uint64_t t0;
  t0 = l0;
  necrosis_bootstrap_rite_98(UINT64_C(9), t0, UINT64_C(1), UINT64_C(0));
  return;
}
static uint64_t necrosis_bootstrap_rite_111(uint64_t l0, uint64_t l1) {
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
  if (t4) goto b2; else goto b6;
b2: ;
  t5 = l2;
  t6 = t5 * UINT64_C(4);
  t7 = t6 + UINT64_C(2);
  t8 = necrosis_bootstrap_rite_88(UINT64_C(0), t7);
  t9 = l3;
  t10 = t9 * UINT64_C(4);
  t11 = t10 + UINT64_C(2);
  t12 = necrosis_bootstrap_rite_88(UINT64_C(0), t11);
  t13 = necrosis_bootstrap_signed_value(t8) < necrosis_bootstrap_signed_value(t12);
  if (t13) goto b3; else goto b4;
b3: ;
  t14 = l2;
  t15 = t14 * UINT64_C(4);
  t16 = t15 + UINT64_C(3);
  t17 = necrosis_bootstrap_rite_88(UINT64_C(0), t16);
  l2 = t17;
  goto b5;
b4: ;
  t18 = l3;
  t19 = t18 * UINT64_C(4);
  t20 = t19 + UINT64_C(3);
  t21 = necrosis_bootstrap_rite_88(UINT64_C(0), t20);
  l3 = t21;
  goto b5;
b5: ;
  goto b1;
b6: ;
  t22 = l2;
  return t22;
}
static void necrosis_bootstrap_rite_113(void) {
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
  t0 = necrosis_bootstrap_rite_87(UINT64_C(0));
  t1 = necrosis_rt_div_wrapping(t0, UINT64_C(4));
  l0 = t1;
  t2 = l0;
  l1 = UINT64_C(0);
  l2 = t2;
  goto b1;
b1: ;
  t3 = l1;
  t4 = l2;
  t5 = necrosis_bootstrap_signed_value(t3) < necrosis_bootstrap_signed_value(t4);
  if (t5) goto b2; else goto b4;
b2: ;
  t6 = l1;
  t7 = t6 * UINT64_C(4);
  necrosis_bootstrap_rite_90(UINT64_C(0), t7, UINT64_C(18446744073709551615));
  goto b3;
b3: ;
  t8 = l1;
  t9 = t8 + UINT64_C(1);
  l1 = t9;
  goto b1;
b4: ;
  t10 = l0;
  l3 = UINT64_C(1);
  l4 = t10;
  goto b5;
b5: ;
  t11 = l3;
  t12 = l4;
  t13 = necrosis_bootstrap_signed_value(t11) < necrosis_bootstrap_signed_value(t12);
  if (t13) goto b6; else goto b8;
b6: ;
  t14 = l3;
  t15 = t14 * UINT64_C(4);
  t16 = t15 + UINT64_C(3);
  t17 = necrosis_bootstrap_rite_88(UINT64_C(0), t16);
  l5 = t17;
  t18 = l3;
  t19 = l5;
  t20 = t19 * UINT64_C(4);
  t21 = necrosis_bootstrap_rite_88(UINT64_C(0), t20);
  necrosis_bootstrap_rite_90(UINT64_C(3), t18, t21);
  t22 = l5;
  t23 = t22 * UINT64_C(4);
  t24 = l3;
  necrosis_bootstrap_rite_90(UINT64_C(0), t23, t24);
  goto b7;
b7: ;
  t25 = l3;
  t26 = t25 + UINT64_C(1);
  l3 = t26;
  goto b5;
b8: ;
  l6 = UINT64_C(1);
  l7 = UINT64_C(1);
  necrosis_bootstrap_rite_90(UINT64_C(2), UINT64_C(0), UINT64_C(0));
  necrosis_bootstrap_rite_90(UINT64_C(0), UINT64_C(2), UINT64_C(0));
  goto b9;
b9: ;
  t27 = l6;
  t28 = necrosis_bootstrap_signed_value(t27) > necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t28) goto b10; else goto b14;
b10: ;
  t29 = l6;
  t30 = t29 - UINT64_C(1);
  t31 = necrosis_bootstrap_rite_88(UINT64_C(2), t30);
  l8 = t31;
  t32 = l8;
  t33 = t32 * UINT64_C(4);
  t34 = necrosis_bootstrap_rite_88(UINT64_C(0), t33);
  l9 = t34;
  t35 = l9;
  t36 = necrosis_bootstrap_signed_value(t35) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t36) goto b11; else goto b12;
b11: ;
  t37 = l8;
  t38 = t37 * UINT64_C(4);
  t39 = t38 + UINT64_C(3);
  t40 = l7;
  necrosis_bootstrap_rite_90(UINT64_C(0), t39, t40);
  t41 = l6;
  t42 = t41 - UINT64_C(1);
  l6 = t42;
  goto b13;
b12: ;
  t43 = l8;
  t44 = t43 * UINT64_C(4);
  t45 = l9;
  t46 = necrosis_bootstrap_rite_88(UINT64_C(3), t45);
  necrosis_bootstrap_rite_90(UINT64_C(0), t44, t46);
  t47 = l9;
  t48 = t47 * UINT64_C(4);
  t49 = t48 + UINT64_C(2);
  t50 = l7;
  necrosis_bootstrap_rite_90(UINT64_C(0), t49, t50);
  t51 = l7;
  t52 = t51 + UINT64_C(1);
  l7 = t52;
  t53 = l6;
  t54 = l9;
  necrosis_bootstrap_rite_90(UINT64_C(2), t53, t54);
  t55 = l6;
  t56 = t55 + UINT64_C(1);
  l6 = t56;
  goto b13;
b13: ;
  goto b9;
b14: ;
  return;
}
static uint64_t necrosis_bootstrap_rite_131(uint64_t l0) {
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
  goto b1;
b1: ;
  t0 = necrosis_bootstrap_rite_87(UINT64_C(25));
  t1 = l0;
  t2 = necrosis_bootstrap_signed_value(t0) <= necrosis_bootstrap_signed_value(t1);
  if (t2) goto b2; else goto b3;
b2: ;
  necrosis_bootstrap_rite_91(UINT64_C(25), UINT64_C(18446744073709551615));
  goto b1;
b3: ;
  t3 = l0;
  t4 = necrosis_bootstrap_rite_88(UINT64_C(25), t3);
  l1 = t4;
  t5 = l1;
  t6 = necrosis_bootstrap_signed_value(t5) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t6) goto b4; else goto b5;
b4: ;
  t7 = l1;
  return t7;
b5: ;
  t8 = necrosis_bootstrap_rite_87(UINT64_C(13));
  l2 = t8;
  necrosis_bootstrap_rite_91(UINT64_C(13), UINT64_C(18446744073709551615));
  t9 = l0;
  t10 = l2;
  necrosis_bootstrap_rite_90(UINT64_C(25), t9, t10);
  t11 = l2;
  return t11;
}
static void necrosis_bootstrap_rite_132(uint64_t l0, uint64_t l1, uint64_t * l2) {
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
  t1 = necrosis_bootstrap_rite_88(UINT64_C(21), t0);
  t2 = l1;
  t3 = t1 != t2;
  if (t3) goto b1; else goto b2;
b1: ;
  t4 = l0;
  t5 = l1;
  necrosis_bootstrap_rite_90(UINT64_C(21), t4, t5);
  t6 = l2;
  t7 = *t6;
  t8 = l0;
  necrosis_bootstrap_rite_90(UINT64_C(2), t7, t8);
  t9 = l2;
  t10 = *t9;
  t11 = t10 + UINT64_C(1);
  t12 = l2;
  *t12 = t11;
  goto b2;
b2: ;
  return;
}
static void necrosis_bootstrap_rite_125(uint64_t l0, uint64_t l1, uint64_t * l2) {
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
  t3 = necrosis_bootstrap_rite_88(UINT64_C(17), t2);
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
  necrosis_bootstrap_rite_90(UINT64_C(17), t9, t12);
  t13 = l2;
  t14 = *t13;
  t15 = l0;
  t16 = t15 * UINT64_C(2);
  t17 = l1;
  t18 = t16 + t17;
  t19 = t18 - UINT64_C(1);
  necrosis_bootstrap_rite_90(UINT64_C(2), t14, t19);
  t20 = l2;
  t21 = *t20;
  t22 = t21 + UINT64_C(1);
  t23 = l2;
  *t23 = t22;
  goto b2;
b2: ;
  return;
}
static void necrosis_bootstrap_rite_110(uint64_t l0) {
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
  void * t41;
  void * t42;
  uint64_t t43;
  void * t44;
  void * t45;
  void * t46;
  l1 = UINT64_C(1);
  necrosis_bootstrap_rite_90(UINT64_C(2), UINT64_C(0), UINT64_C(0));
  necrosis_bootstrap_rite_90(UINT64_C(0), UINT64_C(2), UINT64_C(18446744073709551614));
  goto b1;
b1: ;
  t0 = l1;
  t1 = necrosis_bootstrap_signed_value(t0) > necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t1) goto b2; else goto b8;
b2: ;
  t2 = l1;
  t3 = t2 - UINT64_C(1);
  t4 = necrosis_bootstrap_rite_88(UINT64_C(2), t3);
  l2 = t4;
  t5 = l2;
  t6 = t5 * UINT64_C(4);
  t7 = necrosis_bootstrap_rite_88(UINT64_C(0), t6);
  l3 = t7;
  t8 = l3;
  t9 = necrosis_bootstrap_signed_value(t8) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t9) goto b3; else goto b4;
b3: ;
  t10 = l2;
  t11 = t10 * UINT64_C(4);
  t12 = t11 + UINT64_C(2);
  t13 = necrosis_bootstrap_rite_87(UINT64_C(3));
  necrosis_bootstrap_rite_90(UINT64_C(0), t12, t13);
  t14 = l2;
  necrosis_bootstrap_rite_91(UINT64_C(3), t14);
  t15 = l1;
  t16 = t15 - UINT64_C(1);
  l1 = t16;
  goto b7;
b4: ;
  t17 = l2;
  t18 = t17 * UINT64_C(4);
  t19 = l3;
  t20 = t19 + UINT64_C(2);
  t21 = necrosis_bootstrap_rite_88(UINT64_C(1), t20);
  necrosis_bootstrap_rite_90(UINT64_C(0), t18, t21);
  t22 = l3;
  t23 = t22 + UINT64_C(1);
  t24 = necrosis_bootstrap_rite_88(UINT64_C(1), t23);
  l4 = t24;
  t25 = l4;
  t26 = t25 * UINT64_C(4);
  t27 = t26 + UINT64_C(2);
  t28 = necrosis_bootstrap_rite_88(UINT64_C(0), t27);
  t29 = t28 == UINT64_C(18446744073709551615);
  if (t29) goto b5; else goto b6;
b5: ;
  t30 = l4;
  t31 = t30 * UINT64_C(4);
  t32 = t31 + UINT64_C(2);
  necrosis_bootstrap_rite_90(UINT64_C(0), t32, UINT64_C(18446744073709551614));
  t33 = l1;
  t34 = l4;
  necrosis_bootstrap_rite_90(UINT64_C(2), t33, t34);
  t35 = l1;
  t36 = t35 + UINT64_C(1);
  l1 = t36;
  goto b6;
b6: ;
  goto b7;
b7: ;
  goto b1;
b8: ;
  t37 = necrosis_bootstrap_rite_87(UINT64_C(3));
  t38 = necrosis_bootstrap_rite_87(UINT64_C(0));
  t39 = necrosis_rt_div_wrapping(t38, UINT64_C(4));
  t40 = t37 != t39;
  if (t40) goto b9; else goto b10;
b9: ;
  t41 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t42 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t41, (uintptr_t)t42);
  t43 = l0;
  t44 = necrosis_bootstrap_hold(necrosis_rt_display_int(t43));
  necrosis_rt_vec_push_bits(t41, (uintptr_t)t44);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[20]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 19,
      "\072\040\165\156\162\145\141\143\150\141\142\154\145\040\142\154\157\143\153"};
    t45 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t41, (uintptr_t)t45);
  t46 = necrosis_bootstrap_hold(necrosis_rt_format_join(t41));
  necrosis_rt_release(t41);
  necrosis_rt_panic(t46);
b10: ;
  return;
}
static void necrosis_bootstrap_rite_90(uint64_t l0, uint64_t l1, uint64_t l2) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  void * t5;
  t0 = l0;
  t1 = l1;
  t2 = l2;
  t3 = necrosis_bootstrap_rite_89(t0, t1, t2);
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
static void necrosis_bootstrap_rite_99(uint64_t l0, uint64_t l1) {
  uint64_t t0;
  uint64_t t1;
  t0 = l0;
  t1 = l1;
  necrosis_bootstrap_rite_98(UINT64_C(6), t0, UINT64_C(3), t1);
  return;
}
static void necrosis_bootstrap_rite_102(uint64_t l0, uint64_t l1) {
  uint64_t t0;
  uint64_t t1;
  t0 = l0;
  t1 = l1;
  necrosis_bootstrap_rite_98(UINT64_C(9), t0, UINT64_C(3), t1);
  return;
}
static void necrosis_bootstrap_rite_123(uint64_t l0, uint64_t l1) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  t0 = l0;
  t1 = t0 + UINT64_C(1);
  necrosis_bootstrap_rite_115(t1);
  t2 = l1;
  if (t2) goto b1; else goto b2;
b1: ;
  t3 = l0;
  t4 = t3 + UINT64_C(1);
  necrosis_bootstrap_rite_114(t4, UINT64_C(18446744069414584319));
  goto b3;
b2: ;
  t5 = l0;
  t6 = t5 + UINT64_C(1);
  necrosis_bootstrap_rite_114(t6, UINT64_C(18446744069414584318));
  goto b3;
b3: ;
  return;
}
static void necrosis_bootstrap_rite_117(uint64_t l0, uint64_t l1) {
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
  necrosis_bootstrap_rite_115(t1);
  t2 = l1;
  t3 = t2 + UINT64_C(1);
  necrosis_bootstrap_rite_115(t3);
  t4 = l0;
  t5 = t4 + UINT64_C(1);
  t6 = l1;
  t7 = t6 + UINT64_C(1);
  necrosis_bootstrap_rite_114(t5, t7);
  return;
}
static void necrosis_bootstrap_rite_119(uint64_t l0, uint64_t l1, uint64_t l2) {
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
  goto b1;
b1: ;
  t0 = necrosis_bootstrap_rite_87(UINT64_C(10));
  t1 = l0;
  t2 = necrosis_bootstrap_signed_value(t0) <= necrosis_bootstrap_signed_value(t1);
  if (t2) goto b2; else goto b3;
b2: ;
  necrosis_bootstrap_rite_91(UINT64_C(10), UINT64_C(18446744073709551615));
  goto b1;
b3: ;
  t3 = l1;
  t4 = t3 + UINT64_C(1);
  necrosis_bootstrap_rite_115(t4);
  t5 = necrosis_bootstrap_rite_87(UINT64_C(11));
  l3 = t5;
  t6 = necrosis_bootstrap_rite_94();
  necrosis_bootstrap_rite_91(UINT64_C(11), t6);
  t7 = l2;
  if (t7) goto b4; else goto b5;
b4: ;
  t8 = l1;
  t9 = UINT64_C(18446744073709551615) - t8;
  necrosis_bootstrap_rite_91(UINT64_C(11), t9);
  goto b6;
b5: ;
  t10 = l1;
  necrosis_bootstrap_rite_91(UINT64_C(11), t10);
  goto b6;
b6: ;
  t11 = l0;
  t12 = necrosis_bootstrap_rite_88(UINT64_C(10), t11);
  necrosis_bootstrap_rite_91(UINT64_C(11), t12);
  t13 = l0;
  t14 = l3;
  necrosis_bootstrap_rite_90(UINT64_C(10), t13, t14);
  return;
}
static void necrosis_bootstrap_rite_118(uint64_t l0, uint64_t l1) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  t0 = l0;
  t1 = t0 + UINT64_C(1);
  necrosis_bootstrap_rite_115(t1);
  t2 = l0;
  t3 = t2 + UINT64_C(1);
  necrosis_bootstrap_rite_91(UINT64_C(15), t3);
  t4 = l1;
  necrosis_bootstrap_rite_91(UINT64_C(15), t4);
  return;
}
static void necrosis_bootstrap_rite_130(uint64_t l0, uint64_t l1, uint64_t l2, uint64_t l3, uint64_t l4) {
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
  necrosis_bootstrap_rite_117(t5, t6);
  return;
b5: ;
  t7 = l0;
  t8 = t7 + UINT64_C(1);
  necrosis_bootstrap_rite_115(t8);
  t9 = l3;
  if (t9) goto b6; else goto b9;
b6: ;
  t10 = l0;
  t11 = t10 + UINT64_C(1);
  l6 = t11;
  t12 = l2;
  if (t12) goto b7; else goto b8;
b7: ;
  t13 = l6;
  t14 = UINT64_C(0) - t13;
  l6 = t14;
  goto b8;
b8: ;
  t15 = l1;
  t16 = t15 + UINT64_C(1);
  t17 = l6;
  t18 = l4;
  necrosis_bootstrap_rite_128(t16, t17, UINT64_C(0), UINT64_C(1), t18);
  goto b10;
b9: ;
  t19 = l1;
  t20 = t19 + UINT64_C(1);
  necrosis_bootstrap_rite_115(t20);
  t21 = l0;
  t22 = t21 + UINT64_C(1);
  necrosis_bootstrap_rite_91(UINT64_C(26), t22);
  t23 = l1;
  t24 = t23 + UINT64_C(1);
  necrosis_bootstrap_rite_91(UINT64_C(26), t24);
  goto b10;
b10: ;
  return;
}
static void necrosis_bootstrap_rite_97(uint64_t l0, uint64_t l1) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  uint64_t t5;
  uint64_t t6;
  t0 = l0;
  t1 = t0 * UINT64_C(2);
  t2 = necrosis_bootstrap_rite_94();
  necrosis_bootstrap_rite_90(UINT64_C(5), t1, t2);
  t3 = l0;
  t4 = t3 * UINT64_C(2);
  t5 = t4 + UINT64_C(1);
  t6 = l1;
  necrosis_bootstrap_rite_90(UINT64_C(5), t5, t6);
  return;
}
static void necrosis_bootstrap_rite_95(uint64_t l0) {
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
  t0 = necrosis_bootstrap_rite_94();
  l1 = t0;
  t1 = necrosis_bootstrap_rite_87(UINT64_C(1));
  l2 = t1;
  t2 = l1;
  necrosis_bootstrap_rite_91(UINT64_C(1), t2);
  t3 = l0;
  necrosis_bootstrap_rite_91(UINT64_C(1), t3);
  t4 = l1;
  t5 = t4 * UINT64_C(4);
  t6 = necrosis_bootstrap_rite_88(UINT64_C(0), t5);
  necrosis_bootstrap_rite_91(UINT64_C(1), t6);
  necrosis_bootstrap_rite_91(UINT64_C(1), UINT64_C(18446744073709551615));
  t7 = l1;
  t8 = t7 * UINT64_C(4);
  t9 = l2;
  necrosis_bootstrap_rite_90(UINT64_C(0), t8, t9);
  return;
}
static void necrosis_bootstrap_rite_129(uint64_t l0, uint64_t l1, uint64_t l2, uint64_t l3, uint64_t l4) {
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
  necrosis_bootstrap_rite_115(t1);
  t2 = l0;
  t3 = t2 + UINT64_C(1);
  t4 = l1;
  t5 = t4 + UINT64_C(1);
  t6 = l2;
  t7 = l3;
  t8 = l4;
  necrosis_bootstrap_rite_128(t3, t5, t6, t7, t8);
  return;
}
static void necrosis_bootstrap_rite_127(uint64_t l0, uint64_t l1, uint64_t l2, uint64_t l3, uint64_t l4) {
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
  necrosis_bootstrap_rite_115(t1);
  t2 = l0;
  t3 = t2 + UINT64_C(1);
  necrosis_bootstrap_rite_91(UINT64_C(19), t3);
  t4 = l1;
  t5 = t4 + UINT64_C(1);
  necrosis_bootstrap_rite_91(UINT64_C(19), t5);
  t6 = l2;
  necrosis_bootstrap_rite_91(UINT64_C(19), t6);
  t7 = l3;
  necrosis_bootstrap_rite_91(UINT64_C(19), t7);
  t8 = necrosis_bootstrap_rite_94();
  necrosis_bootstrap_rite_91(UINT64_C(19), t8);
  t9 = l4;
  necrosis_bootstrap_rite_91(UINT64_C(19), t9);
  return;
}
static void necrosis_bootstrap_rite_116(uint64_t l0) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  t0 = l0;
  t1 = t0 + UINT64_C(1);
  necrosis_bootstrap_rite_115(t1);
  t2 = l0;
  t3 = t2 + UINT64_C(1);
  necrosis_bootstrap_rite_114(t3, UINT64_C(0));
  return;
}
static void necrosis_bootstrap_rite_124(uint64_t l0, uint64_t l1) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  t0 = l0;
  t1 = t0 + UINT64_C(1);
  necrosis_bootstrap_rite_115(t1);
  t2 = l0;
  t3 = t2 + UINT64_C(1);
  necrosis_bootstrap_rite_91(UINT64_C(16), t3);
  t4 = l1;
  necrosis_bootstrap_rite_91(UINT64_C(16), t4);
  return;
}
static void necrosis_bootstrap_rite_96(uint64_t l0, uint64_t l1) {
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  t0 = l0;
  necrosis_bootstrap_rite_91(UINT64_C(4), t0);
  t1 = necrosis_bootstrap_rite_94();
  necrosis_bootstrap_rite_91(UINT64_C(4), t1);
  t2 = l1;
  necrosis_bootstrap_rite_91(UINT64_C(4), t2);
  return;
}
static void necrosis_bootstrap_rite_92(uint64_t l0) {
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
  necrosis_bootstrap_rite_85();
  t0 = l0;
  l1 = UINT64_C(0);
  l2 = t0;
  goto b1;
b1: ;
  t1 = l1;
  t2 = l2;
  t3 = necrosis_bootstrap_signed_value(t1) < necrosis_bootstrap_signed_value(t2);
  if (t3) goto b2; else goto b4;
b2: ;
  t4 = l1;
  t5 = t4 * UINT64_C(2);
  necrosis_bootstrap_rite_90(UINT64_C(5), t5, UINT64_C(18446744073709551615));
  t6 = l1;
  t7 = t6 * UINT64_C(2);
  t8 = t7 + UINT64_C(1);
  necrosis_bootstrap_rite_90(UINT64_C(5), t8, UINT64_C(0));
  goto b3;
b3: ;
  t9 = l1;
  t10 = t9 + UINT64_C(1);
  l1 = t10;
  goto b1;
b4: ;
  return;
}
static void necrosis_bootstrap_rite_98(uint64_t l0, uint64_t l1, uint64_t l2, uint64_t l3) {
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
  goto b1;
b1: ;
  t0 = l0;
  t1 = necrosis_bootstrap_rite_87(t0);
  t2 = l1;
  t3 = necrosis_bootstrap_signed_value(t1) <= necrosis_bootstrap_signed_value(t2);
  if (t3) goto b2; else goto b3;
b2: ;
  t4 = l0;
  necrosis_bootstrap_rite_91(t4, UINT64_C(18446744073709551615));
  goto b1;
b3: ;
  t5 = necrosis_bootstrap_rite_87(UINT64_C(7));
  l4 = t5;
  t6 = necrosis_bootstrap_rite_94();
  necrosis_bootstrap_rite_91(UINT64_C(7), t6);
  t7 = l2;
  necrosis_bootstrap_rite_91(UINT64_C(7), t7);
  t8 = l3;
  necrosis_bootstrap_rite_91(UINT64_C(7), t8);
  t9 = l0;
  t10 = l1;
  t11 = necrosis_bootstrap_rite_88(t9, t10);
  necrosis_bootstrap_rite_91(UINT64_C(7), t11);
  t12 = l0;
  t13 = l1;
  t14 = l4;
  necrosis_bootstrap_rite_90(t12, t13, t14);
  return;
}
static void necrosis_bootstrap_rite_93(void) {
  uint64_t l0;
  uint64_t l1;
  uint64_t t0;
  uint64_t t1;
  uint64_t t2;
  uint64_t t3;
  uint64_t t4;
  l0 = UINT64_C(0);
  l1 = UINT64_C(4);
  goto b1;
b1: ;
  t0 = l0;
  t1 = l1;
  t2 = necrosis_bootstrap_signed_value(t0) < necrosis_bootstrap_signed_value(t1);
  if (t2) goto b2; else goto b4;
b2: ;
  necrosis_bootstrap_rite_91(UINT64_C(0), UINT64_C(18446744073709551615));
  goto b3;
b3: ;
  t3 = l0;
  t4 = t3 + UINT64_C(1);
  l0 = t4;
  goto b1;
b4: ;
  return;
}
static void necrosis_bootstrap_rite_120(uint64_t l0, uint64_t l1) {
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
  t0 = l0;
  t1 = t0 * UINT64_C(3);
  l2 = t1;
  t2 = l2;
  t3 = necrosis_bootstrap_rite_88(UINT64_C(12), t2);
  t4 = l1;
  t5 = t3 != t4;
  if (t5) goto b1; else goto b2;
b1: ;
  t6 = l2;
  t7 = l1;
  necrosis_bootstrap_rite_90(UINT64_C(12), t6, t7);
  t8 = l2;
  t9 = t8 + UINT64_C(1);
  necrosis_bootstrap_rite_90(UINT64_C(12), t9, UINT64_C(18446744073709551615));
  t10 = l2;
  t11 = t10 + UINT64_C(2);
  necrosis_bootstrap_rite_90(UINT64_C(12), t11, UINT64_C(18446744073709551615));
  goto b2;
b2: ;
  return;
}
static void necrosis_bootstrap_rite_105(uint64_t l0, uint64_t l1) {
  uint64_t t0;
  uint64_t t1;
  void * t2;
  void * t3;
  uint64_t t4;
  void * t5;
  void * t6;
  uint64_t t7;
  uint64_t t8;
  void * t9;
  void * t10;
  void * t11;
  void * t12;
  void * t13;
  uint64_t t14;
  void * t15;
  void * t16;
  uint64_t t17;
  void * t18;
  void * t19;
  void * t20;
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
  t7 = l0;
  t8 = UINT64_C(18446744073709551615) - t7;
  t9 = necrosis_bootstrap_hold(necrosis_rt_display_int(t8));
  necrosis_rt_vec_push_bits(t2, (uintptr_t)t9);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[32]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 31,
      "\040\151\163\040\156\157\164\040\141\166\141\151\154\141\142\154\145\040\157\156\040\145\166\145\162\171\040\160\141\164\150"};
    t10 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t2, (uintptr_t)t10);
  t11 = necrosis_bootstrap_hold(necrosis_rt_format_join(t2));
  necrosis_rt_release(t2);
  necrosis_rt_panic(t11);
b2: ;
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
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[9]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 8,
      "\072\040\154\157\143\141\154\040"};
    t16 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t12, (uintptr_t)t16);
  t17 = l0;
  t18 = necrosis_bootstrap_hold(necrosis_rt_display_int(t17));
  necrosis_rt_vec_push_bits(t12, (uintptr_t)t18);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[34]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 33,
      "\040\151\163\040\156\157\164\040\151\156\151\164\151\141\154\151\172\145\144\040\157\156\040\145\166\145\162\171\040\160\141\164"
      "\150"};
    t19 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t12, (uintptr_t)t19);
  t20 = necrosis_bootstrap_hold(necrosis_rt_format_join(t12));
  necrosis_rt_release(t12);
  necrosis_rt_panic(t20);
}
static void necrosis_bootstrap_rite_138(uint64_t l0) {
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
  uint64_t * t44;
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
  uint64_t * t62;
  uint64_t t63;
  uint64_t t64;
  t0 = necrosis_bootstrap_rite_87(UINT64_C(15));
  t1 = t0 == UINT64_C(0);
  if (t1) goto b1; else goto b2;
b1: ;
  t2 = necrosis_bootstrap_rite_87(UINT64_C(16));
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
  t5 = necrosis_bootstrap_rite_87(UINT64_C(20));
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
  t8 = necrosis_bootstrap_rite_87(UINT64_C(10));
  t9 = t8 != UINT64_C(0);
  if (t9) goto b9; else goto b20;
b9: ;
  t10 = necrosis_bootstrap_rite_87(UINT64_C(0));
  t11 = necrosis_rt_div_wrapping(t10, UINT64_C(4));
  t12 = t11 * UINT64_C(3);
  l3 = UINT64_C(0);
  l4 = t12;
  goto b10;
b10: ;
  t13 = l3;
  t14 = l4;
  t15 = necrosis_bootstrap_signed_value(t13) < necrosis_bootstrap_signed_value(t14);
  if (t15) goto b11; else goto b13;
b11: ;
  necrosis_bootstrap_rite_91(UINT64_C(12), UINT64_C(0));
  goto b12;
b12: ;
  t16 = l3;
  t17 = t16 + UINT64_C(1);
  l3 = t17;
  goto b10;
b13: ;
  t18 = necrosis_bootstrap_rite_87(UINT64_C(10));
  l5 = UINT64_C(0);
  l6 = t18;
  goto b14;
b14: ;
  t19 = l5;
  t20 = l6;
  t21 = necrosis_bootstrap_signed_value(t19) < necrosis_bootstrap_signed_value(t20);
  if (t21) goto b15; else goto b19;
b15: ;
  t22 = l5;
  t23 = necrosis_bootstrap_rite_88(UINT64_C(10), t22);
  l7 = t23;
  t24 = l7;
  t25 = necrosis_bootstrap_signed_value(t24) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t25) goto b16; else goto b17;
b16: ;
  t26 = l7;
  t27 = l5;
  t28 = l0;
  necrosis_bootstrap_rite_122(t26, t27, t28);
  goto b17;
b17: ;
  goto b18;
b18: ;
  t29 = l5;
  t30 = t29 + UINT64_C(1);
  l5 = t30;
  goto b14;
b19: ;
  goto b20;
b20: ;
  necrosis_bootstrap_rite_126();
  necrosis_bootstrap_rite_136();
  t31 = necrosis_bootstrap_rite_87(UINT64_C(15));
  t32 = necrosis_rt_div_wrapping(t31, UINT64_C(2));
  l8 = UINT64_C(0);
  l9 = t32;
  goto b21;
b21: ;
  t33 = l8;
  t34 = l9;
  t35 = necrosis_bootstrap_signed_value(t33) < necrosis_bootstrap_signed_value(t34);
  if (t35) goto b22; else goto b30;
b22: ;
  l10 = UINT64_C(0);
  t36 = l8;
  t37 = t36 * UINT64_C(2);
  t38 = t37 + UINT64_C(1);
  t39 = necrosis_bootstrap_rite_88(UINT64_C(15), t38);
  l11 = t39;
  t40 = l8;
  t41 = t40 * UINT64_C(2);
  t42 = necrosis_bootstrap_rite_88(UINT64_C(15), t41);
  t43 = l11;
  t44 = &l10;
  necrosis_bootstrap_rite_137(t42, t43, t44);
  goto b23;
b23: ;
  t45 = l10;
  t46 = necrosis_bootstrap_signed_value(t45) > necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t46) goto b24; else goto b28;
b24: ;
  t47 = l10;
  t48 = t47 - UINT64_C(1);
  t49 = necrosis_bootstrap_rite_88(UINT64_C(2), t48);
  l12 = t49;
  t50 = l12;
  t51 = necrosis_bootstrap_signed_value(t50) < necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t51) goto b25; else goto b26;
b25: ;
  t52 = l10;
  t53 = t52 - UINT64_C(1);
  l10 = t53;
  goto b27;
b26: ;
  t54 = l10;
  t55 = t54 - UINT64_C(1);
  t56 = l12;
  t57 = t56 + UINT64_C(1);
  t58 = necrosis_bootstrap_rite_88(UINT64_C(14), t57);
  necrosis_bootstrap_rite_90(UINT64_C(2), t55, t58);
  t59 = l12;
  t60 = necrosis_bootstrap_rite_88(UINT64_C(14), t59);
  t61 = l11;
  t62 = &l10;
  necrosis_bootstrap_rite_137(t60, t61, t62);
  goto b27;
b27: ;
  goto b23;
b28: ;
  goto b29;
b29: ;
  t63 = l8;
  t64 = t63 + UINT64_C(1);
  l8 = t64;
  goto b21;
b30: ;
  return;
}
static void necrosis_bootstrap_rite_139(uint64_t l0, uint64_t l1) {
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
  necrosis_bootstrap_rite_109();
  t0 = l0;
  necrosis_bootstrap_rite_110(t0);
  necrosis_bootstrap_rite_112();
  necrosis_bootstrap_rite_113();
  t1 = l1;
  necrosis_bootstrap_rite_108(t1);
  l2 = UINT64_C(0);
  goto b1;
b1: ;
  t2 = l2;
  t3 = necrosis_bootstrap_rite_87(UINT64_C(4));
  t4 = necrosis_bootstrap_signed_value(t2) < necrosis_bootstrap_signed_value(t3);
  if (t4) goto b2; else goto b14;
b2: ;
  t5 = l2;
  t6 = necrosis_bootstrap_rite_88(UINT64_C(4), t5);
  l3 = t6;
  t7 = l2;
  t8 = t7 + UINT64_C(1);
  t9 = necrosis_bootstrap_rite_88(UINT64_C(4), t8);
  l4 = t9;
  t10 = l2;
  t11 = t10 + UINT64_C(2);
  t12 = necrosis_bootstrap_rite_88(UINT64_C(4), t11);
  l5 = t12;
  t13 = l3;
  t14 = t13 * UINT64_C(2);
  t15 = necrosis_bootstrap_rite_88(UINT64_C(5), t14);
  l6 = t15;
  t16 = l3;
  t17 = t16 * UINT64_C(2);
  t18 = t17 + UINT64_C(1);
  t19 = necrosis_bootstrap_rite_88(UINT64_C(5), t18);
  l7 = t19;
  t20 = l4;
  t21 = t20 * UINT64_C(4);
  t22 = t21 + UINT64_C(2);
  t23 = necrosis_bootstrap_rite_88(UINT64_C(0), t22);
  l8 = t23;
  t24 = l6;
  t25 = l4;
  t26 = t24 == t25;
  if (t26) goto b3; else goto b4;
b3: ;
  t27 = l7;
  t28 = l5;
  t29 = necrosis_bootstrap_signed_value(t27) >= necrosis_bootstrap_signed_value(t28);
  l9 = t29;
  goto b5;
b4: ;
  l9 = 0;
  goto b5;
b5: ;
  t30 = l9;
  if (t30) goto b7; else goto b6;
b6: ;
  t31 = l8;
  t32 = l6;
  t33 = t32 * UINT64_C(4);
  t34 = t33 + UINT64_C(2);
  t35 = necrosis_bootstrap_rite_88(UINT64_C(0), t34);
  t36 = necrosis_bootstrap_signed_value(t31) < necrosis_bootstrap_signed_value(t35);
  l10 = t36;
  goto b8;
b7: ;
  l10 = 1;
  goto b8;
b8: ;
  t37 = l10;
  if (t37) goto b10; else goto b9;
b9: ;
  t38 = l8;
  t39 = l6;
  t40 = t39 * UINT64_C(4);
  t41 = t40 + UINT64_C(3);
  t42 = necrosis_bootstrap_rite_88(UINT64_C(0), t41);
  t43 = necrosis_bootstrap_signed_value(t38) >= necrosis_bootstrap_signed_value(t42);
  l11 = t43;
  goto b11;
b10: ;
  l11 = 1;
  goto b11;
b11: ;
  t44 = l11;
  if (t44) goto b12; else goto b13;
b12: ;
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
b13: ;
  t54 = l2;
  t55 = t54 + UINT64_C(3);
  l2 = t55;
  goto b1;
b14: ;
  t56 = l1;
  necrosis_bootstrap_rite_138(t56);
  return;
}
static void necrosis_bootstrap_rite_126(void) {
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
  uint64_t * t36;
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
  uint64_t * t61;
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
  void * t81;
  void * t82;
  uint64_t t83;
  void * t84;
  void * t85;
  void * t86;
  uint64_t t87;
  uint64_t t88;
  t0 = necrosis_bootstrap_rite_87(UINT64_C(16));
  l0 = t0;
  t1 = l0;
  t2 = t1 == UINT64_C(0);
  if (t2) goto b1; else goto b2;
b1: ;
  return;
b2: ;
  t3 = necrosis_bootstrap_rite_87(UINT64_C(13));
  l1 = t3;
  t4 = l1;
  l2 = UINT64_C(0);
  l3 = t4;
  goto b3;
b3: ;
  t5 = l2;
  t6 = l3;
  t7 = necrosis_bootstrap_signed_value(t5) < necrosis_bootstrap_signed_value(t6);
  if (t7) goto b4; else goto b6;
b4: ;
  necrosis_bootstrap_rite_91(UINT64_C(17), UINT64_C(0));
  necrosis_bootstrap_rite_91(UINT64_C(17), UINT64_C(18446744073709551615));
  goto b5;
b5: ;
  t8 = l2;
  t9 = t8 + UINT64_C(1);
  l2 = t9;
  goto b3;
b6: ;
  l4 = UINT64_C(0);
  t10 = l1;
  l5 = UINT64_C(1);
  l6 = t10;
  goto b7;
b7: ;
  t11 = l5;
  t12 = l6;
  t13 = necrosis_bootstrap_signed_value(t11) < necrosis_bootstrap_signed_value(t12);
  if (t13) goto b8; else goto b18;
b8: ;
  t14 = l5;
  t15 = necrosis_bootstrap_rite_88(UINT64_C(13), t14);
  l7 = t15;
  goto b9;
b9: ;
  t16 = l7;
  t17 = necrosis_bootstrap_signed_value(t16) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t17) goto b10; else goto b16;
b10: ;
  t18 = l7;
  t19 = necrosis_bootstrap_rite_88(UINT64_C(14), t18);
  l8 = t19;
  t20 = l8;
  t21 = necrosis_bootstrap_signed_value(t20) > necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t21) goto b11; else goto b12;
b11: ;
  t22 = necrosis_bootstrap_rite_87(UINT64_C(18));
  l9 = t22;
  t23 = l5;
  necrosis_bootstrap_rite_91(UINT64_C(18), t23);
  t24 = l8;
  t25 = t24 * UINT64_C(2);
  t26 = t25 + UINT64_C(1);
  t27 = necrosis_bootstrap_rite_88(UINT64_C(17), t26);
  necrosis_bootstrap_rite_91(UINT64_C(18), t27);
  t28 = l8;
  t29 = t28 * UINT64_C(2);
  t30 = t29 + UINT64_C(1);
  t31 = l9;
  necrosis_bootstrap_rite_90(UINT64_C(17), t30, t31);
  goto b15;
b12: ;
  l10 = UINT64_C(2);
  t32 = l8;
  t33 = t32 == UINT64_C(18446744069414584319);
  if (t33) goto b13; else goto b14;
b13: ;
  l10 = UINT64_C(1);
  goto b14;
b14: ;
  t34 = l5;
  t35 = l10;
  t36 = &l4;
  necrosis_bootstrap_rite_125(t34, t35, t36);
  goto b15;
b15: ;
  t37 = l7;
  t38 = t37 + UINT64_C(1);
  t39 = necrosis_bootstrap_rite_88(UINT64_C(14), t38);
  l7 = t39;
  goto b9;
b16: ;
  goto b17;
b17: ;
  t40 = l5;
  t41 = t40 + UINT64_C(1);
  l5 = t41;
  goto b7;
b18: ;
  goto b19;
b19: ;
  t42 = l4;
  t43 = necrosis_bootstrap_signed_value(t42) > necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t43) goto b20; else goto b24;
b20: ;
  t44 = l4;
  t45 = t44 - UINT64_C(1);
  l4 = t45;
  t46 = l4;
  t47 = necrosis_bootstrap_rite_88(UINT64_C(2), t46);
  l11 = t47;
  t48 = l11;
  t49 = necrosis_rt_rem(t48, UINT64_C(2));
  t50 = t49 + UINT64_C(1);
  l12 = t50;
  t51 = l11;
  t52 = necrosis_rt_div_wrapping(t51, UINT64_C(2));
  t53 = t52 * UINT64_C(2);
  t54 = t53 + UINT64_C(1);
  t55 = necrosis_bootstrap_rite_88(UINT64_C(17), t54);
  l13 = t55;
  goto b21;
b21: ;
  t56 = l13;
  t57 = necrosis_bootstrap_signed_value(t56) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t57) goto b22; else goto b23;
b22: ;
  t58 = l13;
  t59 = necrosis_bootstrap_rite_88(UINT64_C(18), t58);
  t60 = l12;
  t61 = &l4;
  necrosis_bootstrap_rite_125(t59, t60, t61);
  t62 = l13;
  t63 = t62 + UINT64_C(1);
  t64 = necrosis_bootstrap_rite_88(UINT64_C(18), t63);
  l13 = t64;
  goto b21;
b23: ;
  goto b19;
b24: ;
  t65 = l0;
  t66 = necrosis_rt_div_wrapping(t65, UINT64_C(2));
  l14 = UINT64_C(0);
  l15 = t66;
  goto b25;
b25: ;
  t67 = l14;
  t68 = l15;
  t69 = necrosis_bootstrap_signed_value(t67) < necrosis_bootstrap_signed_value(t68);
  if (t69) goto b26; else goto b30;
b26: ;
  t70 = l14;
  t71 = t70 * UINT64_C(2);
  t72 = necrosis_bootstrap_rite_88(UINT64_C(16), t71);
  l16 = t72;
  t73 = l16;
  t74 = t73 * UINT64_C(2);
  t75 = necrosis_bootstrap_rite_88(UINT64_C(17), t74);
  t76 = t75 != UINT64_C(1);
  if (t76) goto b27; else goto b28;
b27: ;
  t77 = l14;
  t78 = t77 * UINT64_C(2);
  t79 = t78 + UINT64_C(1);
  t80 = necrosis_bootstrap_rite_88(UINT64_C(16), t79);
  l17 = t80;
  t81 = necrosis_bootstrap_hold(necrosis_rt_vec_new(3));
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[10]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 9,
      "\115\111\122\040\154\151\156\145\040"};
    t82 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t81, (uintptr_t)t82);
  t83 = l17;
  t84 = necrosis_bootstrap_hold(necrosis_rt_display_int(t83));
  necrosis_rt_vec_push_bits(t81, (uintptr_t)t84);
  {
    static const struct { ObjectHeader header; uint64_t length; unsigned char bytes[76]; } text = {
      {.count = IMMORTAL, .kind = KIND_STRING}, 75,
      "\072\040\163\164\141\143\153\040\162\145\146\145\162\145\156\143\145\163\040\143\141\156\040\157\156\154\171\040\151\156\151\164"
      "\151\141\154\151\172\145\040\141\040\162\145\143\157\162\144\040\143\162\145\141\164\145\144\040\151\156\040\164\150\145\040\143"
      "\165\162\162\145\156\164\040\162\151\164\145"};
    t85 = necrosis_bootstrap_hold(&text.length);
  }
  necrosis_rt_vec_push_bits(t81, (uintptr_t)t85);
  t86 = necrosis_bootstrap_hold(necrosis_rt_format_join(t81));
  necrosis_rt_release(t81);
  necrosis_rt_panic(t86);
b28: ;
  goto b29;
b29: ;
  t87 = l14;
  t88 = t87 + UINT64_C(1);
  l14 = t88;
  goto b25;
b30: ;
  return;
}
static void necrosis_bootstrap_rite_108(uint64_t l0) {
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
  t0 = necrosis_bootstrap_rite_87(UINT64_C(6));
  l1 = t0;
  t1 = necrosis_bootstrap_rite_87(UINT64_C(9));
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
  t7 = necrosis_bootstrap_rite_87(UINT64_C(0));
  t8 = necrosis_rt_div_wrapping(t7, UINT64_C(4));
  t9 = t8 * UINT64_C(2);
  l4 = UINT64_C(0);
  l5 = t9;
  goto b6;
b6: ;
  t10 = l4;
  t11 = l5;
  t12 = necrosis_bootstrap_signed_value(t10) < necrosis_bootstrap_signed_value(t11);
  if (t12) goto b7; else goto b9;
b7: ;
  necrosis_bootstrap_rite_91(UINT64_C(8), UINT64_C(0));
  goto b8;
b8: ;
  t13 = l4;
  t14 = t13 + UINT64_C(1);
  l4 = t14;
  goto b6;
b9: ;
  t15 = l1;
  l6 = UINT64_C(0);
  l7 = t15;
  goto b10;
b10: ;
  t16 = l6;
  t17 = l7;
  t18 = necrosis_bootstrap_signed_value(t16) < necrosis_bootstrap_signed_value(t17);
  if (t18) goto b11; else goto b15;
b11: ;
  t19 = l6;
  t20 = necrosis_bootstrap_rite_88(UINT64_C(6), t19);
  l8 = t20;
  t21 = l8;
  t22 = necrosis_bootstrap_signed_value(t21) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t22) goto b12; else goto b13;
b12: ;
  t23 = l8;
  t24 = l6;
  t25 = l6;
  t26 = t25 + UINT64_C(1);
  t27 = l6;
  t28 = l0;
  t29 = necrosis_bootstrap_signed_value(t27) < necrosis_bootstrap_signed_value(t28);
  necrosis_bootstrap_rite_107(t23, t24, t26, t29);
  goto b13;
b13: ;
  goto b14;
b14: ;
  t30 = l6;
  t31 = t30 + UINT64_C(1);
  l6 = t31;
  goto b10;
b15: ;
  t32 = l2;
  l9 = UINT64_C(0);
  l10 = t32;
  goto b16;
b16: ;
  t33 = l9;
  t34 = l10;
  t35 = necrosis_bootstrap_signed_value(t33) < necrosis_bootstrap_signed_value(t34);
  if (t35) goto b17; else goto b21;
b17: ;
  t36 = l9;
  t37 = necrosis_bootstrap_rite_88(UINT64_C(9), t36);
  l11 = t37;
  t38 = l11;
  t39 = necrosis_bootstrap_signed_value(t38) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t39) goto b18; else goto b19;
b18: ;
  t40 = l11;
  t41 = l9;
  t42 = UINT64_C(18446744073709551615) - t41;
  t43 = l1;
  t44 = l9;
  t45 = t43 + t44;
  t46 = t45 + UINT64_C(1);
  necrosis_bootstrap_rite_107(t40, t42, t46, 0);
  goto b19;
b19: ;
  goto b20;
b20: ;
  t47 = l9;
  t48 = t47 + UINT64_C(1);
  l9 = t48;
  goto b16;
b21: ;
  return;
}
static void necrosis_bootstrap_rite_137(uint64_t l0, uint64_t l1, uint64_t * l2) {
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
  uint64_t * t17;
  uint64_t t18;
  uint64_t t19;
  uint64_t * t20;
  uint64_t t21;
  uint64_t t22;
  uint64_t * t23;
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
  t10 = l0;
  t11 = UINT64_C(18446744073709551615) - t10;
  necrosis_bootstrap_rite_86(t11);
  return;
b4: ;
  t12 = l0;
  t13 = necrosis_bootstrap_rite_88(UINT64_C(13), t12);
  l3 = t13;
  t14 = l3;
  t15 = necrosis_bootstrap_signed_value(t14) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t15) goto b5; else goto b6;
b5: ;
  t16 = l0;
  necrosis_bootstrap_rite_90(UINT64_C(13), t16, UINT64_C(18446744073709551614));
  t17 = l2;
  t18 = *t17;
  t19 = l3;
  necrosis_bootstrap_rite_90(UINT64_C(2), t18, t19);
  t20 = l2;
  t21 = *t20;
  t22 = t21 + UINT64_C(1);
  t23 = l2;
  *t23 = t22;
  goto b6;
b6: ;
  return;
}
static void necrosis_bootstrap_rite_135(uint64_t l0, uint64_t l1, uint64_t l2, uint64_t l3) {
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
  necrosis_bootstrap_rite_132(t0, t1, t2);
  goto b1;
b1: ;
  t3 = l4;
  t4 = necrosis_bootstrap_signed_value(t3) > necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t4) goto b2; else goto b29;
b2: ;
  t5 = l4;
  t6 = t5 - UINT64_C(1);
  l4 = t6;
  t7 = l4;
  t8 = necrosis_bootstrap_rite_88(UINT64_C(2), t7);
  l6 = t8;
  t9 = l6;
  t10 = necrosis_bootstrap_rite_88(UINT64_C(13), t9);
  l7 = t10;
  goto b3;
b3: ;
  t11 = l7;
  t12 = necrosis_bootstrap_signed_value(t11) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t12) goto b4; else goto b28;
b4: ;
  t13 = l7;
  t14 = necrosis_bootstrap_rite_88(UINT64_C(14), t13);
  l8 = t14;
  t15 = l8;
  t16 = necrosis_bootstrap_signed_value(t15) > necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t16) goto b5; else goto b6;
b5: ;
  t17 = l8;
  t18 = l2;
  t19 = &l4;
  necrosis_bootstrap_rite_132(t17, t18, t19);
  goto b6;
b6: ;
  t20 = l8;
  t21 = t20 == UINT64_C(18446744069414584319);
  if (t21) goto b7; else goto b11;
b7: ;
  t22 = l3;
  if (t22) goto b8; else goto b9;
b8: ;
  t23 = necrosis_bootstrap_rite_87(UINT64_C(24));
  l9 = t23;
  t24 = l1;
  necrosis_bootstrap_rite_91(UINT64_C(24), t24);
  t25 = l6;
  t26 = necrosis_bootstrap_rite_88(UINT64_C(23), t25);
  necrosis_bootstrap_rite_91(UINT64_C(24), t26);
  t27 = l6;
  t28 = l9;
  necrosis_bootstrap_rite_90(UINT64_C(23), t27, t28);
  goto b10;
b9: ;
  t29 = l6;
  t30 = l1;
  t31 = &l5;
  necrosis_bootstrap_rite_134(t29, t30, t31);
  goto b10;
b10: ;
  goto b27;
b11: ;
  t32 = l3;
  t33 = !t32;
  if (t33) goto b12; else goto b13;
b12: ;
  t34 = l8;
  t35 = t34 == UINT64_C(18446744069414584318);
  l10 = t35;
  goto b14;
b13: ;
  l10 = 0;
  goto b14;
b14: ;
  t36 = l10;
  if (t36) goto b15; else goto b20;
b15: ;
  t37 = l6;
  t38 = necrosis_bootstrap_rite_87(UINT64_C(25));
  t39 = necrosis_bootstrap_signed_value(t37) < necrosis_bootstrap_signed_value(t38);
  if (t39) goto b16; else goto b19;
b16: ;
  t40 = l6;
  t41 = necrosis_bootstrap_rite_88(UINT64_C(25), t40);
  l11 = t41;
  t42 = l11;
  t43 = necrosis_bootstrap_signed_value(t42) >= necrosis_bootstrap_signed_value(UINT64_C(0));
  if (t43) goto b17; else goto b18;
b17: ;
  t44 = l1;
  t45 = t44 + UINT64_C(1);
  t46 = necrosis_bootstrap_rite_88(UINT64_C(20), t45);
  t47 = l11;
  necrosis_bootstrap_rite_114(t46, t47);
  goto b18;
b18: ;
  goto b19;
b19: ;
  goto b26;
b20: ;
  t48 = l3;
  t49 = !t48;
  if (t49) goto b21; else goto b22;
b21: ;
  t50 = l8;
  t51 = necrosis_bootstrap_signed_value(t50) < necrosis_bootstrap_signed_value(UINT64_C(0));
  l12 = t51;
  goto b23;
b22: ;
  l12 = 0;
  goto b23;
b23: ;
  t52 = l12;
  if (t52) goto b24; else goto b25;
b24: ;
  t53 = l1;
  t54 = t53 + UINT64_C(1);
  t55 = necrosis_bootstrap_rite_88(UINT64_C(20), t54);
  t56 = l8;
  necrosis_bootstrap_rite_114(t55, t56);
  goto b25;
b25: ;
  goto b26;
b26: ;
  goto b27;
b27: ;
  t57 = l7;
  t58 = t57 + UINT64_C(1);
  t59 = necrosis_bootstrap_rite_88(UINT64_C(14), t58);
  l7 = t59;
  goto b3;
b28: ;
  goto b1;
b29: ;
  return;
}
int main(int argc, char **argv) {
  necrosis_rt_set_args(argc, argv);
  necrosis_bootstrap_rite_84();
  necrosis_rt_check_owners();
  necrosis_rt_check_live();
  return 0;
}
