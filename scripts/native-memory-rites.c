/* Checks and times the runtime's memory from C, whichever language it is written in.
 * `native-backend.py --part memory` builds this with a runtime.
 *
 * `check` prints a line for each failure, and `speed` one for each kind of work.
 * `collections` is the part of `check` that the whole runtime in C passes too. */

#include <fcntl.h>
#include <inttypes.h>
#include <math.h>
#include <setjmp.h>
#include <signal.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/resource.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

void necrosis_rt_retain(const void *value);
void necrosis_rt_release(const void *value);
void necrosis_rt_check_live(void);
int64_t necrosis_rt_block_take(int64_t size);
void necrosis_rt_block_give(int64_t address, int64_t size);
int64_t necrosis_rt_block_resize(int64_t address, int64_t old, int64_t new);

const void *necrosis_rt_display_int(int64_t value);
const void *necrosis_rt_display_float(uint64_t bits);
uint64_t necrosis_rt_float_rem(uint64_t left, uint64_t right);
const void *necrosis_rt_option_none(void);
const void *necrosis_rt_option_wrap(int64_t tag, uint64_t bits);
int64_t necrosis_rt_option_is_some(const void *option);
int64_t necrosis_rt_option_int(const void *option);
uint64_t necrosis_rt_option_payload(const void *option, int64_t tag);
const void *necrosis_rt_result_wrap(int64_t tag, uint64_t bits);
const void *necrosis_rt_result_ok(int64_t value);
const void *necrosis_rt_result_ok_str(const void *text);
const void *necrosis_rt_result_err(const void *text);
int64_t necrosis_rt_result_is_ok(const void *result);
int64_t necrosis_rt_result_int(const void *result);
const void *necrosis_rt_result_str(const void *result);
const void *necrosis_rt_result_error(const void *result);
void *necrosis_rt_record_new(int64_t count);
void necrosis_rt_record_set(void *record, int64_t index, int64_t tag, uint64_t bits);
uint64_t necrosis_rt_record_get(void *record, int64_t index, int64_t tag);
void *necrosis_rt_vec_new(int64_t tag);
void *necrosis_rt_read_bytes(const void *path, void *vector);
void necrosis_rt_vec_push(void *vector, int64_t value);
void necrosis_rt_vec_push_bits(void *vector, uint64_t value);
void necrosis_rt_str_vec_push(void *vector, const void *text);
int64_t necrosis_rt_vec_len(const void *vector);
int64_t necrosis_rt_vec_index(const void *vector, int64_t index);
uint64_t necrosis_rt_vec_index_bits(const void *vector, int64_t index);
const void *necrosis_rt_str_vec_index(const void *vector, int64_t index);
void necrosis_rt_vec_set(void *vector, int64_t index, uint64_t value);
const void *necrosis_rt_vec_get(const void *vector, int64_t index);
const void *necrosis_rt_vec_get_tagged(const void *vector, int64_t index, int64_t tag);
const void *necrosis_rt_str_vec_get(const void *vector, int64_t index);
const void *necrosis_rt_vec_pop(void *vector);
const void *necrosis_rt_vec_pop_tagged(void *vector, int64_t tag);
const void *necrosis_rt_str_vec_pop(void *vector);
void *necrosis_rt_map_new(int64_t key_tag, int64_t value_tag);
void necrosis_rt_map_insert(void *map, uint64_t key, uint64_t value);
const void *necrosis_rt_map_get(const void *map, uint64_t key, int64_t value_tag);
int64_t necrosis_rt_map_len(const void *map);
int64_t necrosis_rt_map_find(const void *map, uint64_t key, uint64_t *value);
int64_t necrosis_rt_set_insert(void *map, uint64_t key);
int64_t necrosis_rt_set_contains(const void *map, uint64_t key);
void *necrosis_rt_queue_new(int64_t tag);
void necrosis_rt_queue_push(void *queue, uint64_t value);
int64_t necrosis_rt_queue_take(void *queue, uint64_t *value);
const void *necrosis_rt_queue_pop(void *queue);
const void *necrosis_rt_queue_pop_tagged(void *queue, int64_t tag);
const void *necrosis_rt_queue_peek(const void *queue);
const void *necrosis_rt_queue_peek_tagged(const void *queue, int64_t tag);
int64_t necrosis_rt_queue_len(const void *queue);

int64_t necrosis_rt_object_new(int64_t size, int64_t kind);
int64_t necrosis_rt_new_text(int64_t length);
int64_t necrosis_rt_region_take(int64_t region, int64_t size);
void necrosis_rt_region_give(int64_t region);
int64_t necrosis_rt_str_equal(const void *left, const void *right);
void *necrosis_rt_own_bits(uint64_t bits);
uint64_t necrosis_rt_read_owned_bits(const void *owner);
void *necrosis_rt_own_str(const void *text);
const void *necrosis_rt_read_owned_str(const void *owner);
void *necrosis_rt_own_record(const void *record);
void *necrosis_rt_read_owned_record(const void *owner);
void *necrosis_rt_own_option(const void *option);
const void *necrosis_rt_read_owned_option(const void *owner);
void *necrosis_rt_own_result(const void *result);
const void *necrosis_rt_read_owned_result(const void *owner);
void *necrosis_rt_own_vector(const void *vector);
void *necrosis_rt_read_owned_vector(const void *owner);
void *necrosis_rt_new_owned_vector(int64_t tag);
void necrosis_rt_owned_vector_push(void *owner, uint64_t value);
void *necrosis_rt_own_map(const void *map);
void *necrosis_rt_read_owned_map(const void *owner);
void *necrosis_rt_new_owned_map(int64_t key_tag, int64_t value_tag);
void *necrosis_rt_own_queue(const void *queue);
void *necrosis_rt_read_owned_queue(const void *owner);
void *necrosis_rt_new_owned_queue(int64_t tag);
void *necrosis_rt_owner_payload(void *owner);
void necrosis_rt_drop_owned(void *owner);
void necrosis_rt_clean_up(void **slots, int64_t counted, int64_t owned);
void necrosis_rt_check_owners(void);
void necrosis_rt_print_int(int64_t value);
void necrosis_rt_print_float(uint64_t bits);
void necrosis_rt_print_bool(int64_t value);
void necrosis_rt_print_char(int64_t value);
void necrosis_rt_print_str(const void *text);
void necrosis_rt_print(const void *text);
void necrosis_rt_eprint_str(const void *text);
void necrosis_rt_flush(void);
_Noreturn void necrosis_rt_exit(int64_t code);
const void *necrosis_rt_read_line(void);
const void *necrosis_rt_read_all(void);
const void *necrosis_rt_result_str(const void *result);
void necrosis_rt_memory_lesion(int64_t number);
int64_t necrosis_rt_add(int64_t left, int64_t right);
int64_t necrosis_rt_sub(int64_t left, int64_t right);
int64_t necrosis_rt_mul(int64_t left, int64_t right);
int64_t necrosis_rt_div(int64_t left, int64_t right);
int64_t necrosis_rt_rem(int64_t left, int64_t right);
int64_t necrosis_rt_div_wrapping(int64_t left, int64_t right);

/* From `native-memory-rites.nc`. */
int64_t test_load_at(int64_t address, int64_t distance);
int64_t test_load(int64_t address, int64_t which);
void test_store_at(int64_t address, int64_t distance, int64_t value);
void test_store(int64_t address, int64_t which, int64_t value);
void test_store_zero(int64_t address);
int64_t test_state(void);
int64_t test_state_twice(int64_t distance);
int64_t test_high(int64_t left, int64_t right);
int64_t test_high_same(int64_t value);
int64_t test_high_busy(int64_t left, int64_t right);
int64_t test_early(int64_t n);
int64_t test_early_last(int64_t a, int64_t b, int64_t c, int64_t d, int64_t e, int64_t f, int64_t g, int64_t h);
int64_t test_early_constant(int64_t n, int64_t other);
void test_early_nothing(int64_t address, int64_t n);
int64_t test_times(int64_t value, int64_t which);
int64_t test_times_busy(int64_t value);
int64_t test_is_utf8(int64_t address, int64_t count);
/* The memory that the runtime has of its own. */
enum { STATE_SIZE = 320, STATE_MALLOC = 160, STATE_OUT_MODE = 224, STATE_ARGUMENT_COUNT = 256, STATE_ARGUMENTS = 264 };
extern int64_t necrosis_state[STATE_SIZE / 8];

/* The kind of a value that holds no others. */
enum { PLAIN = 1, VECTOR_KIND = 5, MAP_KIND = 6, QUEUE_KIND = 7 };
enum { INT = 1, TEXT = 3, RECORD = 4, OPTION = 5, RESULT = 6 };

static int failures;

static void expect(int holds, const char *check, const char *what) {
    if (!holds) {
        failures++;
        printf("%s: %s\n", check, what);
    }
}

/* The count is the first part of the header, 16 bytes before the value. */
static uint32_t count_of(const void *value) {
    uint32_t count;
    memcpy(&count, (const char *)value - 16, sizeof count);
    return count;
}

static uint64_t bits(const void *value) {
    return (uint64_t)(uintptr_t)value;
}

static uint64_t text(int64_t value) {
    return bits(necrosis_rt_display_int(value));
}

static int64_t address_of(const void *place) {
    return (int64_t)(uintptr_t)place;
}

static void check_access(void) {
    static const int64_t distances[] = {0, 4, 6, 4092, -16};
    static const uint32_t values[] = {0x80000000, 0x7fffffff, 0xffffffff, 1};
    unsigned char bytes[8192];
    for (size_t i = 0; i < sizeof distances / sizeof *distances; i++) {
        int64_t distance = distances[i];
        unsigned char *base = bytes + 64;
        for (size_t j = 0; j < sizeof values / sizeof *values; j++) {
            int32_t expected = (int32_t)values[j];
            for (int constant = 0; constant < 2; constant++) {
                unsigned char wanted[sizeof bytes];
                memset(bytes, 0x5a, sizeof bytes);
                memset(wanted, 0x5a, sizeof wanted);
                memcpy(wanted + 64 + distance, &values[j], 4);
                /* The upper half must not go anywhere. */
                (constant ? test_store : test_store_at)(address_of(base), distance, expected + (INT64_C(3) << 32));
                expect(!memcmp(bytes, wanted, sizeof bytes), "access", "four bytes are not stored alone");
                expect((constant ? test_load : test_load_at)(address_of(base), distance) == expected,
                       "access", "four bytes are not read with their sign");
            }
        }
    }
    uint32_t guarded[3] = {1, 2, 3};
    test_store_zero(address_of(guarded));
    expect(guarded[0] == 1 && !guarded[1] && guarded[2] == 3, "access", "a zero is not stored alone");
}

/* The first check, since the others use this memory. */
static void check_state(void) {
    expect(test_state() == address_of(necrosis_state), "state", "C has another address");
    expect(test_state_twice(8) == address_of(necrosis_state) + 8, "state", "the address changes");
    expect(test_state() % 16 == 0, "state", "the address is not a multiple of 16");
    for (int place = 0; place < STATE_SIZE; place += 8) {
        expect(place == STATE_MALLOC || !necrosis_state[place / 8], "state", "the memory does not start as zeros");
    }
}

static void check_reuse(void) {
#ifndef NECROSIS_DEBUG_ALLOC
    const void *first = necrosis_rt_option_wrap(INT, 1);
    uintptr_t address = (uintptr_t)first;
    necrosis_rt_release(first);
    const void *second = necrosis_rt_option_wrap(INT, 2);
    expect((uintptr_t)second == address, "reuse", "a released block is not used again");
    necrosis_rt_release(second);
#endif
}

static void check_chain(void) {
    const void *chain = necrosis_rt_option_wrap(INT, 7);
    for (int i = 0; i < 1000000; i++) {
        chain = necrosis_rt_option_wrap(OPTION, bits(chain));
    }
    necrosis_rt_release(chain);
}

static void check_shared(void) {
    void *record = necrosis_rt_record_new(1);
    necrosis_rt_record_set(record, 0, INT, 7);
    necrosis_rt_retain(record);
    const void *first = necrosis_rt_option_wrap(RECORD, bits(record));
    const void *second = necrosis_rt_option_wrap(RECORD, bits(record));
    necrosis_rt_release(first);
    expect(count_of(record) == 1, "shared", "the record does not have one reference");
    expect(necrosis_rt_record_get(record, 0, INT) == 7, "shared", "the field is not 7");
    necrosis_rt_release(second);
}

/* What these leave behind is found by `necrosis_rt_check_live`. */
static void check_kinds(void) {
    necrosis_rt_release(necrosis_rt_option_wrap(TEXT, text(1)));
    necrosis_rt_release(necrosis_rt_result_wrap(TEXT, text(2)));
    necrosis_rt_release(necrosis_rt_result_wrap(-1, text(3)));
    void *record = necrosis_rt_record_new(3);
    necrosis_rt_record_set(record, 0, TEXT, text(4));
    necrosis_rt_record_set(record, 2, TEXT, text(5));
    necrosis_rt_release(record);

    void *vector = necrosis_rt_vec_new(TEXT);
    void *map = necrosis_rt_map_new(TEXT, TEXT);
    void *half = necrosis_rt_map_new(INT, TEXT);
    void *queue = necrosis_rt_queue_new(TEXT);
    for (int i = 0; i < 100; i++) {
        necrosis_rt_vec_push_bits(vector, text(i));
        necrosis_rt_map_insert(map, text(i), text(-i));
        necrosis_rt_map_insert(half, (uint64_t)i, text(i));
        necrosis_rt_queue_push(queue, text(i));
        /* The queue's first value moves on, so that its values wrap. */
        if (i % 3 == 0) {
            necrosis_rt_release(necrosis_rt_queue_pop_tagged(queue, TEXT));
        }
    }
    necrosis_rt_release(vector);
    necrosis_rt_release(map);
    necrosis_rt_release(half);
    necrosis_rt_release(queue);

    necrosis_rt_release(necrosis_rt_vec_new(TEXT));
    necrosis_rt_release(necrosis_rt_map_new(TEXT, TEXT));
    necrosis_rt_release(necrosis_rt_queue_new(TEXT));
}

/* The file that `check_read_bytes` reads: this program, which is larger than any block. */
static const char *itself;

/* A read gets its room in one step, between pushes that grow the same vector. */
static void check_read_bytes(void) {
    size_t length = strlen(itself);
    char *path = (char *)(uintptr_t)necrosis_rt_new_text((int64_t)length);
    memcpy(path + 8, itself, length);
    path[8 + length] = '\0';
    void *vector = necrosis_rt_vec_new(INT);
    necrosis_rt_vec_push(vector, -1);
    for (int i = 0; i < 2; i++) {
        void *read = necrosis_rt_read_bytes(path, vector);
        expect(necrosis_rt_result_is_ok(read) == 1, "read bytes", "the program cannot be read");
        necrosis_rt_release(read);
        necrosis_rt_vec_push(vector, -2);
    }
    FILE *file = fopen(itself, "rb");
    int64_t at = 1;
    for (int byte; file && (byte = fgetc(file)) != EOF; at++) {
        if (necrosis_rt_vec_index(vector, at) != byte) {
            break;
        }
    }
    int64_t size = at - 1;
    expect(file && feof(file) && size > 0, "read bytes", "a byte is not that of the file");
    expect(necrosis_rt_vec_len(vector) == 2 * size + 3, "read bytes", "the length is not right");
    expect(necrosis_rt_vec_index(vector, 0) == -1 && necrosis_rt_vec_index(vector, size + 1) == -2,
           "read bytes", "what was there before is gone");
    if (file) {
        fclose(file);
    }
    necrosis_rt_release(vector);
    necrosis_rt_release(path);
}

/* With their headers, the first two are the largest of the small blocks. */
static void check_edges(void) {
    static const int64_t sizes[] = {240, 240, 241, 241};
    enum { COUNT = sizeof sizes / sizeof *sizes };
    for (int turn = 0; turn < 2; turn++) {
        unsigned char *values[COUNT];
        for (int i = 0; i < COUNT; i++) {
            values[i] = (unsigned char *)(uintptr_t)necrosis_rt_object_new(sizes[i], PLAIN);
            expect(address_of(values[i]) % 16 == 0, "edges", "a value is not at a multiple of 16");
            memset(values[i], i + 1, (size_t)sizes[i]);
        }
        for (int i = 0; i < COUNT; i++) {
            expect(count_of(values[i]) == 1, "edges", "a value does not have one reference");
            for (int64_t at = 0; at < sizes[i]; at++) {
                expect(values[i][at] == i + 1, "edges", "two values share memory");
            }
            necrosis_rt_release(values[i]);
        }
    }
}

/* A literal is in memory that is only for reading, so that a write ends this program. */
static void check_untouched(void) {
    static const struct {
        uint32_t count;
        uint16_t kind;
        uint16_t size_class;
        uint64_t next;
        int64_t length;
        char bytes[8];
    } literal = {.count = 0x80000000, .kind = PLAIN, .length = 4, .bytes = "text"};
    for (int i = 0; i < 1000; i++) {
        necrosis_rt_retain(NULL);
        necrosis_rt_release(NULL);
        necrosis_rt_retain(&literal.length);
        necrosis_rt_release(&literal.length);
        necrosis_rt_release(&literal.length);
    }
    expect(count_of(&literal.length) == 0x80000000, "untouched", "a literal has another count");
}

/* Whether a child process ends with this lesion. */
static int ends_with(void (*work)(void), const char *lesion) {
    FILE *errors = tmpfile();
    if (!errors) {
        return 0;
    }
    fflush(stdout);
    pid_t child = fork();
    if (child == 0) {
        dup2(fileno(errors), STDERR_FILENO);
        work();
        _exit(0);
    }
    int status = 0;
    char printed[256] = "";
    int ended = child > 0 && waitpid(child, &status, 0) == child;
    rewind(errors);
    size_t length = fread(printed, 1, sizeof printed - 1, errors);
    fclose(errors);
    size_t expected = strlen(lesion);
    /* A sanitizer can print a warning before the lesion. */
    return ended && WIFEXITED(status) && WEXITSTATUS(status) == 1
        && length > expected && printed[length - 1] == '\n'
        && !strncmp(printed + length - 1 - expected, lesion, expected);
}

static void take_the_most(void) {
    necrosis_rt_object_new(INT64_MAX, PLAIN);
}

static void take_too_much(void) {
    necrosis_rt_object_new(INT64_MAX - 16, PLAIN);
}

static void take_less_than_none(void) {
    necrosis_rt_object_new(-1, PLAIN);
}

static void check_too_large(void) {
#ifdef NECROSIS_OWN_MEMORY
    const char *most = "lesion: native allocation is too large";
#else
    /* A size in C has one more bit, and only the C library refuses this one. */
    const char *most = "lesion: native allocation failed";
#endif
    expect(ends_with(take_the_most, most), "too-large", "the highest number of bytes has another end");
    expect(ends_with(take_too_much, "lesion: native allocation failed"), "too-large", "a refusal has another end");
    expect(ends_with(take_less_than_none, "lesion: native allocation is too large"), "too-large", "a negative size has another end");
}

static void check_none(void) {
    for (int i = 0; i < 1000; i++) {
        const void *none = necrosis_rt_option_none();
        necrosis_rt_retain(none);
        necrosis_rt_release(none);
        necrosis_rt_release(none);
    }
    const void *none = necrosis_rt_option_none();
    int64_t tag;
    memcpy(&tag, none, sizeof tag);
    expect(tag == 0 && !necrosis_rt_option_is_some(none), "none", "it has something");
    expect(count_of(none) == 0x80000000, "none", "it has another count");
    /* As part of other values, it goes with them and stays. */
    necrosis_rt_release(necrosis_rt_option_wrap(OPTION, bits(none)));
    expect(count_of(none) == 0x80000000, "none", "it went with what held it");
}

/* An option of a text, a record or a result is that value itself. */
static void check_direct_options(void) {
    const void *words = necrosis_rt_display_int(1);
    expect(necrosis_rt_option_wrap(TEXT, bits(words)) == words, "options", "one of a text is another object");
    expect(necrosis_rt_option_is_some(words) == 1, "options", "one of a text has nothing");
    expect(necrosis_rt_option_payload(words, TEXT) == bits(words), "options", "one of a text has another");
    void *record = necrosis_rt_record_new(0);
    expect(necrosis_rt_option_wrap(RECORD, bits(record)) == record, "options", "one of a record is another object");
    expect(necrosis_rt_option_payload(record, RECORD) == bits(record), "options", "one of a record has another");
    necrosis_rt_release(record);
    const void *result = necrosis_rt_result_ok(1);
    expect(necrosis_rt_option_wrap(RESULT, bits(result)) == result, "options", "one of a result is another object");
    expect(necrosis_rt_option_payload(result, RESULT) == bits(result), "options", "one of a result has another");
    necrosis_rt_release(result);
    const void *outer = necrosis_rt_option_wrap(OPTION, bits(words));
    expect(outer != words, "options", "one of an option is that option");
    expect(necrosis_rt_option_payload(outer, OPTION) == bits(words), "options", "one of an option has another");
    necrosis_rt_release(outer);
}

static void check_results(void) {
    const void *some = necrosis_rt_option_wrap(INT, UINT64_MAX);
    expect(necrosis_rt_option_is_some(some) == 1, "results", "an option has nothing");
    expect(necrosis_rt_option_int(some) == -1, "results", "an option has another number");
    necrosis_rt_release(some);
    const void *number = necrosis_rt_result_ok(INT64_MIN);
    expect(necrosis_rt_result_is_ok(number) == 1, "results", "a number is an error");
    expect(necrosis_rt_result_int(number) == INT64_MIN, "results", "a result has another number");
    necrosis_rt_release(number);
    const void *words = necrosis_rt_display_int(1);
    const void *good = necrosis_rt_result_ok_str(words);
    expect(necrosis_rt_result_is_ok(good) == 1, "results", "a text is an error");
    expect(necrosis_rt_result_str(good) == words, "results", "a result has another text");
    necrosis_rt_release(good);
    words = necrosis_rt_display_int(2);
    const void *bad = necrosis_rt_result_err(words);
    expect(necrosis_rt_result_is_ok(bad) == 0, "results", "an error is not one");
    expect(necrosis_rt_result_error(bad) == words, "results", "an error has another text");
    necrosis_rt_release(bad);
}

static void check_empty_record(void) {
    void *empty = necrosis_rt_record_new(0);
    int64_t length;
    memcpy(&length, empty, sizeof length);
    expect(length == 0, "empty-record", "a record without fields has some");
    necrosis_rt_release(empty);
    /* Its block has had other values, which must not stay in the fields. */
    unsigned char *used = (unsigned char *)(uintptr_t)necrosis_rt_object_new(56, PLAIN);
    memset(used, TEXT, 56);
    necrosis_rt_release(used);
    void *record = necrosis_rt_record_new(3);
    for (int64_t i = 0; i < 3; i++) {
        expect(necrosis_rt_record_get(record, i, 0) == 0, "empty-record", "a field that is not set has something");
    }
    necrosis_rt_release(record);
}

static void make_record_of_less_than_none(void) {
    necrosis_rt_record_new(-1);
}

static void make_largest_record(void) {
    necrosis_rt_record_new(INT64_MAX);
}

static void get_before_first(void) {
    necrosis_rt_record_get(necrosis_rt_record_new(1), -1, INT);
}

static void get_after_last(void) {
    necrosis_rt_record_get(necrosis_rt_record_new(1), 1, INT);
}

static void set_after_last(void) {
    necrosis_rt_record_set(necrosis_rt_record_new(1), 1, INT, 1);
}

static void set_twice(void) {
    void *record = necrosis_rt_record_new(1);
    necrosis_rt_record_set(record, 0, INT, 1);
    necrosis_rt_record_set(record, 0, INT, 1);
}

static void get_another_tag(void) {
    void *record = necrosis_rt_record_new(1);
    necrosis_rt_record_set(record, 0, INT, 1);
    necrosis_rt_record_get(record, 0, TEXT);
}

static void open_none(void) {
    necrosis_rt_option_payload(necrosis_rt_option_none(), INT);
}

static void open_none_as_none(void) {
    necrosis_rt_option_payload(necrosis_rt_option_none(), 0);
}

static void open_text_as_record(void) {
    necrosis_rt_option_payload(necrosis_rt_option_wrap(TEXT, text(1)), RECORD);
}

static void open_another_option(void) {
    necrosis_rt_option_payload(necrosis_rt_option_wrap(INT, 1), TEXT);
}

static void open_another_result(void) {
    necrosis_rt_result_error(necrosis_rt_result_ok(1));
}

static void check_lesions(void) {
    static const struct {
        void (*work)(void);
        const char *lesion;
    } ends[] = {
        {make_record_of_less_than_none, "lesion: invalid record size"},
        {make_largest_record, "lesion: invalid record size"},
        {get_before_first, "lesion: record field index is out of bounds"},
        {get_after_last, "lesion: record field index is out of bounds"},
        {set_after_last, "lesion: record field index is out of bounds"},
        {set_twice, "lesion: record field is already initialized"},
        {get_another_tag, "lesion: record field tissue does not match"},
        {open_none, "lesion: accessed an absent Option payload"},
        {open_none_as_none, "lesion: accessed an absent Option payload"},
        {open_another_option, "lesion: invalid native Option payload"},
        {open_text_as_record, "lesion: invalid native Option payload"},
        {open_another_result, "lesion: invalid native Result payload"},
    };
    for (size_t i = 0; i < sizeof ends / sizeof *ends; i++) {
        expect(ends_with(ends[i].work, ends[i].lesion), "lesions", ends[i].lesion);
    }
}

/* Whether an option has these bits. Its reference goes. */
static int gives(const void *option, int64_t tag, uint64_t wanted) {
    int same = necrosis_rt_option_is_some(option) && necrosis_rt_option_payload(option, tag) == wanted;
    necrosis_rt_release(option);
    return same;
}

static int gives_none(const void *option) {
    int none = !necrosis_rt_option_is_some(option);
    necrosis_rt_release(option);
    return none;
}

/* Three vectors that grow in turns, so that none has the memory after it for long. */
static void check_vectors_in_turns(int64_t tag, int64_t count) {
    enum { VECTORS = 3 };
    void *vectors[VECTORS];
    for (int which = 0; which < VECTORS; which++) {
        vectors[which] = necrosis_rt_vec_new(tag);
    }
    for (int64_t i = 0; i < count; i++) {
        for (int which = 0; which < VECTORS; which++) {
            int64_t number = i * VECTORS + which;
            necrosis_rt_vec_push_bits(vectors[which], tag == TEXT ? text(number) : (uint64_t)number);
        }
    }
    for (int which = 0; which < VECTORS; which++) {
        expect(necrosis_rt_vec_len(vectors[which]) == count, "vectors", "one of three has another length");
        for (int64_t i = 0; i < count; i++) {
            int64_t number = i * VECTORS + which;
            uint64_t found = necrosis_rt_vec_index_bits(vectors[which], i);
            if (tag == TEXT) {
                uint64_t wanted = text(number);
                expect(necrosis_rt_str_equal((const void *)(uintptr_t)found, (const void *)(uintptr_t)wanted),
                       "vectors", "one of three has another text");
                necrosis_rt_release((const void *)(uintptr_t)wanted);
            } else {
                expect(found == (uint64_t)number, "vectors", "one of three has another number");
            }
        }
        necrosis_rt_release(vectors[which]);
    }
}

static void check_vectors(void) {
    enum { COUNT = 1000 };
    void *vector = necrosis_rt_vec_new(INT);
    expect(necrosis_rt_vec_len(vector) == 0, "vectors", "a new vector has values");
    expect(gives_none(necrosis_rt_vec_pop_tagged(vector, INT)), "vectors", "an empty vector gives a value");
    expect(gives_none(necrosis_rt_vec_get_tagged(vector, 0, INT)), "vectors", "an empty vector has a first value");
    for (int64_t i = 0; i < COUNT; i++) {
        if (i % 2) {
            necrosis_rt_vec_push(vector, -i);
        } else {
            necrosis_rt_vec_push_bits(vector, (uint64_t)-i);
        }
    }
    expect(necrosis_rt_vec_len(vector) == COUNT, "vectors", "the length is not the number of values");
    for (int64_t i = 0; i < COUNT; i++) {
        expect(necrosis_rt_vec_index(vector, i) == -i, "vectors", "a number is not at its index");
        expect(necrosis_rt_vec_index_bits(vector, i) == (uint64_t)-i, "vectors", "bits are not at their index");
        expect(gives(necrosis_rt_vec_get(vector, i), INT, (uint64_t)-i), "vectors", "an option has another number");
    }
    static const int64_t outside[] = {-1, COUNT, INT64_MIN, INT64_MAX};
    for (size_t i = 0; i < sizeof outside / sizeof *outside; i++) {
        expect(gives_none(necrosis_rt_vec_get_tagged(vector, outside[i], INT)), "vectors", "there is a value outside");
    }
    for (int64_t i = COUNT; i-- > 0;) {
        expect(gives(i % 2 ? necrosis_rt_vec_pop(vector) : necrosis_rt_vec_pop_tagged(vector, INT), INT, (uint64_t)-i),
               "vectors", "the last value is not first to go");
    }
    expect(gives_none(necrosis_rt_vec_pop(vector)), "vectors", "a vector gives more than it had");
    necrosis_rt_release(vector);

    void *texts = necrosis_rt_vec_new(TEXT);
    const void *first = necrosis_rt_display_int(1);
    const void *second = necrosis_rt_display_int(2);
    necrosis_rt_retain(first);
    necrosis_rt_str_vec_push(texts, first);
    expect(count_of(first) == 2, "vectors", "a push changes the count");
    expect(necrosis_rt_str_vec_index(texts, 0) == first && count_of(first) == 2, "vectors", "a read by index is not as it was");
    const void *found = necrosis_rt_vec_get_tagged(texts, 0, TEXT);
    expect(count_of(first) == 3, "vectors", "an option does not add a reference");
    expect(gives(found, TEXT, bits(first)) && count_of(first) == 2, "vectors", "an option keeps its reference");
    expect(gives(necrosis_rt_str_vec_get(texts, 0), TEXT, bits(first)), "vectors", "an option has another text");
    necrosis_rt_retain(first);
    necrosis_rt_vec_set(texts, 0, bits(first));
    expect(count_of(first) == 2, "vectors", "setting a value to itself changes its count");
    necrosis_rt_retain(second);
    necrosis_rt_vec_set(texts, 0, bits(second));
    expect(count_of(first) == 1 && count_of(second) == 2, "vectors", "setting a value does not release the old one");
    found = necrosis_rt_str_vec_pop(texts);
    expect(count_of(second) == 2, "vectors", "a pop changes the count");
    expect(gives(found, TEXT, bits(second)) && count_of(second) == 1, "vectors", "a pop gives another text");
    necrosis_rt_release(texts);
    necrosis_rt_release(first);
    necrosis_rt_release(second);

    /* Memory for 32 values is the largest that has a class. */
    static const int64_t counts[] = {31, 32, 33, 63, 64, 65, 5000};
    for (size_t i = 0; i < sizeof counts / sizeof *counts; i++) {
        check_vectors_in_turns(INT, counts[i]);
        check_vectors_in_turns(TEXT, counts[i]);
    }
}

/* A text of these bytes, with one byte changed if `at` is not negative. */
static uint64_t text_of(int64_t length, int64_t at) {
    char *made = (char *)(uintptr_t)necrosis_rt_new_text(length);
    for (int64_t i = 0; i < length; i++) {
        /* Some bytes are above 127, which must not be taken as negative. */
        made[8 + i] = (char)(0xf0 + i % 16);
    }
    if (at >= 0) {
        made[8 + at] = 'x';
    }
    return bits(made);
}

static int contains_text(const void *set, int64_t length, int64_t at) {
    uint64_t key = text_of(length, at);
    int found = (int)necrosis_rt_set_contains(set, key);
    necrosis_rt_release((const void *)(uintptr_t)key);
    return found;
}

static void check_number_keys(void) {
    enum { FEW = 5, MANY = 1000, COUNT = FEW + 2 * MANY };
    static uint64_t keys[COUNT] = {0, UINT64_MAX, 1, (uint64_t)INT64_MIN, INT64_MAX};
    for (int64_t i = 0; i < MANY; i++) {
        keys[FEW + i] = (uint64_t)(i + 1) << 32;
        keys[FEW + MANY + i] = (uint64_t)(1000000 + i);
    }
    void *map = necrosis_rt_map_new(INT, INT);
    expect(gives_none(necrosis_rt_map_get(map, 0, INT)), "maps", "an empty map has a value");
    expect(!necrosis_rt_set_contains(map, 0), "maps", "an empty map has a key");
    for (int i = 0; i < COUNT; i++) {
        necrosis_rt_map_insert(map, keys[i], (uint64_t)-i);
        expect(necrosis_rt_map_len(map) == i + 1, "maps", "the length is not the number of keys");
    }
    for (int i = 0; i < COUNT; i++) {
        expect(gives(necrosis_rt_map_get(map, keys[i], INT), INT, (uint64_t)-i), "maps", "a key has another value");
    }
    static const uint64_t absent[] = {2, UINT64_MAX - 1, (uint64_t)INT64_MIN + 1, INT64_MAX - 1, 999999, 1001000};
    for (size_t i = 0; i < sizeof absent / sizeof *absent; i++) {
        expect(gives_none(necrosis_rt_map_get(map, absent[i], INT)), "maps", "a key that is not there has a value");
    }
    for (uint64_t i = 1; i <= MANY; i++) {
        expect(!necrosis_rt_set_contains(map, (i << 32) + 1) && !necrosis_rt_set_contains(map, (i << 32) - 1),
               "maps", "there is a key next to a multiple");
    }
    necrosis_rt_release(map);
}

static void check_text_keys(void) {
    static const int64_t lengths[] = {0, 1, 7, 8, 9, 16, 17};
    enum { COUNT = sizeof lengths / sizeof *lengths };
    void *set = necrosis_rt_map_new(TEXT, INT);
    for (int i = 0; i < COUNT; i++) {
        expect(necrosis_rt_set_insert(set, text_of(lengths[i], -1)) == 1, "text-keys", "a new text is not new");
    }
    for (int i = 0; i < COUNT; i++) {
        int64_t length = lengths[i];
        expect(contains_text(set, length, -1), "text-keys", "the same bytes are not found");
        if (length) {
            expect(!contains_text(set, length, 0), "text-keys", "another first byte is found");
            expect(!contains_text(set, length, length - 1), "text-keys", "another last byte is found");
            expect(necrosis_rt_set_insert(set, text_of(length, 0)) == 1, "text-keys", "another first byte is not new");
            if (length > 1) {
                expect(necrosis_rt_set_insert(set, text_of(length, length - 1)) == 1, "text-keys", "another last byte is not new");
            }
            expect(contains_text(set, length, 0) && contains_text(set, length, length - 1), "text-keys", "a pair is not found");
        }
    }
    expect(!contains_text(set, 6, -1) && !contains_text(set, 18, -1), "text-keys", "another length is found");
    expect(necrosis_rt_map_len(set) == 7 + 6 + 5, "text-keys", "the length is not the number of texts");
    necrosis_rt_release(set);
}

/* The last four bytes of an entry are zero without a key, and otherwise an odd number that
 * tells most texts apart. */
static void check_marks(void) {
    enum { COUNT = 100, PLACES = 256 };
    void *set = necrosis_rt_map_new(TEXT, INT);
    for (int64_t i = 0; i < COUNT; i++) {
        necrosis_rt_set_insert(set, text(i));
    }
    int64_t fields[3];
    memcpy(fields, set, sizeof fields);
    expect(fields[1] == PLACES, "marks", "the set has another number of entries");
    const unsigned char *entries = (const unsigned char *)(uintptr_t)fields[2];
    int full = 0, odd = 0, ones = 0;
    for (int i = 0; i < PLACES; i++) {
        uint32_t mark;
        memcpy(&mark, entries + 24 * i + 16, sizeof mark);
        full += mark != 0;
        odd += mark & 1;
        ones += mark == 1;
    }
    expect(full == COUNT && odd == COUNT, "marks", "not every key has a mark");
    expect(ones == 0, "marks", "a text has the mark of a number");
    necrosis_rt_release(set);
}

static void check_maps(void) {
    void *map = necrosis_rt_map_new(TEXT, TEXT);
    const void *key = (const void *)(uintptr_t)text_of(9, -1);
    const void *same = (const void *)(uintptr_t)text_of(9, -1);
    const void *old = necrosis_rt_display_int(1);
    const void *new = necrosis_rt_display_int(2);
    necrosis_rt_retain(key);
    necrosis_rt_retain(same);
    necrosis_rt_retain(old);
    necrosis_rt_retain(new);
    necrosis_rt_map_insert(map, bits(key), bits(old));
    expect(count_of(key) == 2 && count_of(old) == 2, "maps", "an insert changes a count");
    const void *found = necrosis_rt_map_get(map, bits(same), TEXT);
    expect(count_of(old) == 3, "maps", "an option does not add a reference");
    expect(gives(found, TEXT, bits(old)) && count_of(old) == 2, "maps", "an option keeps its reference");
    necrosis_rt_map_insert(map, bits(same), bits(new));
    expect(necrosis_rt_map_len(map) == 1, "maps", "a key that is there again changes the length");
    expect(count_of(key) == 2, "maps", "the first key does not stay");
    expect(count_of(same) == 1, "maps", "the second key is not released");
    expect(count_of(old) == 1 && count_of(new) == 2, "maps", "the old value is not released");
    expect(gives(necrosis_rt_map_get(map, bits(key), TEXT), TEXT, bits(new)), "maps", "the value is not the new one");
    /* The same key and value as before, each with a reference to give away. */
    necrosis_rt_retain(key);
    necrosis_rt_retain(new);
    necrosis_rt_map_insert(map, bits(key), bits(new));
    expect(count_of(key) == 2 && count_of(new) == 2, "maps", "the same key and value change their counts");
    necrosis_rt_release(map);
    expect(count_of(key) == 1 && count_of(new) == 1, "maps", "a released map keeps a reference");
    necrosis_rt_release(key);
    necrosis_rt_release(same);
    necrosis_rt_release(old);
    necrosis_rt_release(new);

    void *set = necrosis_rt_map_new(INT, INT);
    expect(necrosis_rt_set_insert(set, 5) == 1, "maps", "a new key is not new");
    expect(necrosis_rt_set_insert(set, 5) == 0, "maps", "a key is new again");
    expect(necrosis_rt_set_contains(set, 5) == 1 && necrosis_rt_map_len(set) == 1, "maps", "a set does not have its key");
    necrosis_rt_release(set);
}

/* A queue with the numbers from 3 to 9. When it grew, its values went around the end. */
static void *turned_queue(int64_t tag) {
    void *queue = necrosis_rt_queue_new(tag);
    for (int64_t i = 0; i < 4; i++) {
        necrosis_rt_queue_push(queue, tag == TEXT ? text(i) : (uint64_t)i);
    }
    for (int64_t i = 0; i < 3; i++) {
        necrosis_rt_release(necrosis_rt_queue_pop_tagged(queue, tag));
    }
    for (int64_t i = 4; i < 10; i++) {
        necrosis_rt_queue_push(queue, tag == TEXT ? text(i) : (uint64_t)i);
    }
    return queue;
}

static void check_queues(void) {
    void *queue = turned_queue(INT);
    expect(necrosis_rt_queue_len(queue) == 7, "queues", "the length is not the number of values");
    for (uint64_t i = 3; i < 10; i++) {
        expect(gives(necrosis_rt_queue_peek(queue), INT, i), "queues", "the first value is another");
        expect(gives(i % 2 ? necrosis_rt_queue_pop(queue) : necrosis_rt_queue_pop_tagged(queue, INT), INT, i),
               "queues", "the values have another order");
    }
    expect(necrosis_rt_queue_len(queue) == 0, "queues", "an empty queue has a length");
    expect(gives_none(necrosis_rt_queue_pop(queue)) && gives_none(necrosis_rt_queue_peek(queue)), "queues", "an empty queue has a value");
    necrosis_rt_release(queue);
    queue = necrosis_rt_queue_new(INT);
    expect(gives_none(necrosis_rt_queue_pop_tagged(queue, INT)) && gives_none(necrosis_rt_queue_peek_tagged(queue, INT)),
           "queues", "a new queue has a value");
    necrosis_rt_release(queue);

    queue = turned_queue(TEXT);
    /* Take four more and add as many, so that the values go around the end of 8 places. */
    for (int64_t i = 0; i < 4; i++) {
        necrosis_rt_release(necrosis_rt_queue_pop_tagged(queue, TEXT));
        necrosis_rt_queue_push(queue, text(10 + i));
    }
    necrosis_rt_release(queue);
    queue = necrosis_rt_queue_new(TEXT);
    const void *value = necrosis_rt_display_int(1);
    necrosis_rt_retain(value);
    necrosis_rt_queue_push(queue, bits(value));
    const void *found = necrosis_rt_queue_peek_tagged(queue, TEXT);
    expect(count_of(value) == 3 && necrosis_rt_queue_len(queue) == 1, "queues", "a look at the first value does not add a reference");
    expect(gives(found, TEXT, bits(value)), "queues", "the first text is another");
    found = necrosis_rt_queue_pop_tagged(queue, TEXT);
    expect(count_of(value) == 2 && necrosis_rt_queue_len(queue) == 0, "queues", "a pop changes the count");
    necrosis_rt_release(found);
    necrosis_rt_release(queue);
    necrosis_rt_release(value);
}

static void *vector_of_one(void) {
    void *vector = necrosis_rt_vec_new(INT);
    necrosis_rt_vec_push_bits(vector, 1);
    return vector;
}

static void read_before_first(void) { necrosis_rt_vec_index_bits(vector_of_one(), -1); }
static void read_after_last(void) { necrosis_rt_vec_index_bits(vector_of_one(), 1); }
static void read_least(void) { necrosis_rt_vec_index_bits(vector_of_one(), INT64_MIN); }
static void read_number_after_last(void) { necrosis_rt_vec_index(vector_of_one(), 1); }
static void read_text_after_last(void) { necrosis_rt_str_vec_index(vector_of_one(), 1); }
static void set_before_first(void) { necrosis_rt_vec_set(vector_of_one(), -1, 1); }
static void set_after_last_value(void) { necrosis_rt_vec_set(vector_of_one(), 1, 1); }
static void set_least(void) { necrosis_rt_vec_set(vector_of_one(), INT64_MIN, 1); }

/* Collections that say they have this many places, one more than what can still double. */
static const int64_t VALUE_PLACES = SIZE_MAX / 8 / 2 + 1, ENTRY_PLACES = SIZE_MAX / 24 / 2 + 1;

static void *written(int64_t kind, const int64_t *fields, size_t size) {
    void *value = (void *)(uintptr_t)necrosis_rt_object_new((int64_t)size, kind);
    memcpy(value, fields, size);
    return value;
}

static void fill_vector(void) {
    const int64_t fields[] = {VALUE_PLACES, VALUE_PLACES, 0, INT};
    necrosis_rt_vec_push_bits(written(VECTOR_KIND, fields, sizeof fields), 1);
}

static void fill_map(void) {
    static const int64_t empty[3];
    const int64_t fields[] = {ENTRY_PLACES / 2, ENTRY_PLACES, address_of(empty), INT, INT, 0, 0};
    necrosis_rt_map_insert(written(MAP_KIND, fields, sizeof fields), 0, 1);
}

static void fill_queue(void) {
    const int64_t fields[] = {0, VALUE_PLACES, VALUE_PLACES, 0, INT, 0};
    necrosis_rt_queue_push(written(QUEUE_KIND, fields, sizeof fields), 1);
}

/* Whether memory that a collection had is what the next block of its size gets. */
static int waits(int64_t address, int64_t size) {
    int64_t next = necrosis_rt_block_take(size);
    necrosis_rt_block_give(next, size);
    return next == address;
}

static void check_growth(void) {
#ifndef NECROSIS_DEBUG_ALLOC
    void *vector = necrosis_rt_vec_new(INT);
    void *map = necrosis_rt_map_new(INT, INT);
    void *queue = necrosis_rt_queue_new(INT);
    int64_t values = 0, entries = 0, places = 0;
    for (uint64_t i = 0; i < 5; i++) {
        values = ((int64_t *)vector)[2];
        necrosis_rt_vec_push_bits(vector, i);
    }
    expect(waits(values, 32), "growth", "the first memory of a vector is not given back");
    for (uint64_t i = 0; i < 5; i++) {
        entries = ((int64_t *)map)[2];
        necrosis_rt_map_insert(map, i, i);
    }
    expect(waits(entries, 192), "growth", "the first memory of a map is not given back");
    for (uint64_t i = 0; i < 5; i++) {
        places = ((int64_t *)queue)[3];
        necrosis_rt_queue_push(queue, i);
    }
    expect(waits(places, 32), "growth", "the first memory of a queue is not given back");
    necrosis_rt_release(vector);
    necrosis_rt_release(map);
    necrosis_rt_release(queue);
#endif
}

static void resize_to_less_than_none(void) {
    necrosis_rt_block_resize(necrosis_rt_block_take(512), 512, -1);
}

static void resize_to_the_most(void) {
    necrosis_rt_block_resize(necrosis_rt_block_take(512), 512, INT64_MAX);
}

static void check_resize(void) {
    /* Blocks of up to 256 bytes have a class. */
    static const int64_t sizes[][2] = {
        {0, 64}, {64, 128}, {240, 256}, {256, 257}, {256, 512}, {257, 512}, {512, 1024}, {1024, 1048576},
    };
    for (size_t i = 0; i < sizeof sizes / sizeof *sizes; i++) {
        int64_t old = sizes[i][0], new = sizes[i][1];
        int64_t address = old ? necrosis_rt_block_take(old) : 0;
        if (old) {
            memset((void *)(uintptr_t)address, 0x5a, (size_t)old);
        }
        int64_t resized = necrosis_rt_block_resize(address, old, new);
        unsigned char *bytes = (unsigned char *)(uintptr_t)resized;
        int same = 1;
        for (int64_t at = 0; at < old; at++) {
            same &= bytes[at] == 0x5a;
        }
        expect(same, "resize", "the old bytes are not at the start");
#ifndef NECROSIS_DEBUG_ALLOC
        if (old && old <= 256) {
            expect(waits(address, old), "resize", "the old block is not given back");
        }
#endif
        memset(bytes, 0xa5, (size_t)new);
        necrosis_rt_block_give(resized, new);
    }
    /* The C library may take a new size of zero as an order to free the block. */
    necrosis_rt_block_give(necrosis_rt_block_resize(necrosis_rt_block_take(0), 0, 0), 0);
#ifdef NECROSIS_OWN_MEMORY
    const char *negative = "lesion: native allocation is too large";
#else
    const char *negative = "lesion: native allocation failed";
#endif
    expect(ends_with(resize_to_less_than_none, negative), "resize", "a negative size has another end");
    expect(ends_with(resize_to_the_most, "lesion: native allocation failed"), "resize", "a refusal has another end");
}

/* The next of the pseudo-random keys that a state gives. */
static uint64_t random_key(uint64_t *state) {
    *state = *state * UINT64_C(6364136223846793005) + UINT64_C(1442695040888963407);
    return *state;
}

/* The entries with a key that stand together, in the mean over all keys. A search may have
   to pass all of them, so keys that crowd make a map slow. Pseudo-random keys come first,
   as keys that crowd may arrive late. */
static double crowd(uint64_t stride, uint64_t count, uint64_t good) {
    void *set = necrosis_rt_map_new(INT, INT);
    uint64_t state = 1;
    for (uint64_t i = 0; i < good; i++) {
        necrosis_rt_set_insert(set, random_key(&state));
    }
    for (uint64_t i = 0; i < count; i++) {
        necrosis_rt_set_insert(set, i * stride);
    }
    int64_t capacity = ((int64_t *)set)[1];
    const char *entries = (const char *)((int64_t *)set)[2];
    double together = 0, sum = 0;
    for (int64_t i = 0; i <= capacity; i++) {
        if (i < capacity && *(const int32_t *)(entries + i * 24 + 16)) {
            together++;
        } else {
            sum += together * together;
            together = 0;
        }
    }
    necrosis_rt_release(set);
    return sum / (double)(good + count);
}

/* Multiples of this crowd when one product is their hash. */
#define CROWDING UINT64_C(0xf1de83e19937733d)

/* Keys that are evenly far apart, such as places in a grid, must not crowd. */
static void check_crowds(void) {
    static const uint64_t far[] = {100000, 102334155, 1000003, UINT64_C(1) << 32, UINT64_C(1) << 48, (uint64_t)-205,
                                   CROWDING};
    double worst = 0;
    for (uint64_t stride = 1; stride <= 2000; stride++) {
        double found = crowd(stride, 1000, 0);
        worst = found > worst ? found : worst;
    }
    for (size_t i = 0; i < sizeof far / sizeof *far; i++) {
        double found = crowd(far[i], 16384, 0);
        worst = found > worst ? found : worst;
    }
    double late = crowd(CROWDING, 20000, 40000);
    worst = late > worst ? late : worst;
    expect(worst < 20, "crowds", "keys that are evenly far apart crowd");
}

/* The last field of a map is 1 once its keys have crowded. */
static int64_t crowded_field(const void *map) {
    return ((const int64_t *)map)[6];
}

/* A map or a set that changes its hash, with good keys before those that crowd. */
static void check_changed_map(uint64_t good, int is_set) {
    enum { HALF = 500, MOST_KEYS = 1000 + 2 * HALF + 2 };
    static uint64_t keys[MOST_KEYS];
    uint64_t state = 1;
    int count = 0;
    for (uint64_t i = 0; i < good; i++) {
        keys[count++] = random_key(&state);
    }
    for (int64_t i = -HALF; i < HALF; i++) {
        keys[count++] = (uint64_t)i * CROWDING;
    }
    keys[count++] = (uint64_t)INT64_MIN;
    keys[count++] = INT64_MAX;
    void *map = necrosis_rt_map_new(INT, INT);
    int new = 1;
    for (int i = 0; i < count; i++) {
        if (is_set) {
            new &= necrosis_rt_set_insert(map, keys[i]) == 1;
        } else {
            necrosis_rt_map_insert(map, keys[i], (uint64_t)i);
        }
    }
    expect(new, "changed-maps", "a new key is not new");
    expect(crowded_field(map) == 1, "changed-maps", "keys that crowd do not change the hash");
    expect(necrosis_rt_map_len(map) == count, "changed-maps", "the length is not the number of keys");
    int found = 1;
    for (int i = 0; i < count; i++) {
        found &= gives(necrosis_rt_map_get(map, keys[i], INT), INT, is_set ? 0 : (uint64_t)i);
    }
    expect(found, "changed-maps", "a key has another value");
    int absent = 1;
    for (uint64_t i = HALF; i < 3 * HALF; i++) {
        absent &= !necrosis_rt_set_contains(map, i * CROWDING);
    }
    expect(absent, "changed-maps", "a key that is not there is found");
    int kept = 1;
    for (int i = 0; i < count; i++) {
        if (is_set) {
            kept &= necrosis_rt_set_insert(map, keys[i]) == 0;
        } else {
            necrosis_rt_map_insert(map, keys[i], (uint64_t)-i);
            kept &= gives(necrosis_rt_map_get(map, keys[i], INT), INT, (uint64_t)-i);
        }
    }
    expect(kept && necrosis_rt_map_len(map) == count, "changed-maps", "a key that is there again is not replaced");
    necrosis_rt_release(map);
}

/* Good keys leave the hash as it is. */
static void check_unchanged_map(uint64_t count, int is_random) {
    void *map = necrosis_rt_map_new(INT, INT);
    uint64_t state = 1;
    for (uint64_t i = 0; i < count; i++) {
        necrosis_rt_map_insert(map, is_random ? random_key(&state) : i, i);
    }
    expect(crowded_field(map) == 0, "changed-maps", "good keys change the hash");
    necrosis_rt_release(map);
}

/* Keys whose searches all start at the last entry, however many there are, and so go around
   the end. The hash of a multiple of `CROWDING` with one product is the factor. */
static void check_end_keys(uint64_t good, uint64_t count, int crowds) {
    void *set = necrosis_rt_map_new(INT, INT);
    uint64_t state = 1;
    for (uint64_t i = 0; i < good; i++) {
        necrosis_rt_set_insert(set, random_key(&state));
    }
    for (uint64_t i = 1; i <= count; i++) {
        necrosis_rt_set_insert(set, (0 - i) * CROWDING);
    }
    expect(crowded_field(set) == crowds, "changed-maps",
           crowds ? "keys that go around the end do not change the hash" : "a few keys that go around the end change the hash");
    int found = 1;
    for (uint64_t i = 1; i <= count; i++) {
        found &= necrosis_rt_set_contains(set, (0 - i) * CROWDING) == 1;
    }
    expect(found, "changed-maps", "a key that went around the end is not found");
    necrosis_rt_release(set);
}

static void check_changed_maps(void) {
    for (int is_set = 0; is_set < 2; is_set++) {
        check_changed_map(0, is_set);
        check_changed_map(1000, is_set);
    }
    check_unchanged_map(10000, 0);
    check_unchanged_map(100000, 1);
    check_end_keys(0, 40, 1);   /* Too near for one new key, so only a growth sees them. */
    check_end_keys(300, 80, 1); /* No growth follows, so only a new key sees them. */
    /* Near their start, so only a distance that is not counted around the end changes the
       hash: at the second key, or when the fifth grows the set. */
    check_end_keys(0, 5, 0);
}

static void check_collection_lesions(void) {
    static const struct {
        void (*work)(void);
        const char *lesion;
    } ends[] = {
        {read_before_first, "lesion: index out of bounds"},
        {read_after_last, "lesion: index out of bounds"},
        {read_least, "lesion: index out of bounds"},
        {read_number_after_last, "lesion: index out of bounds"},
        {read_text_after_last, "lesion: index out of bounds"},
        {set_before_first, "lesion: index out of bounds"},
        {set_after_last_value, "lesion: index out of bounds"},
        {set_least, "lesion: index out of bounds"},
        {fill_vector, "lesion: vector is too large"},
        {fill_map, "lesion: map is too large"},
        {fill_queue, "lesion: queue is too large"},
    };
    for (size_t i = 0; i < sizeof ends / sizeof *ends; i++) {
        expect(ends_with(ends[i].work, ends[i].lesion), "collection-lesions", ends[i].lesion);
    }
}

static int64_t lesion_number;

static void end_with_number(void) { necrosis_rt_memory_lesion(lesion_number); }

static void check_memory_lesions(void) {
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
    for (size_t i = 0; i < sizeof messages / sizeof *messages; i++) {
        lesion_number = (int64_t)i;
        expect(ends_with(end_with_number, messages[i]), "memory-lesions", messages[i]);
    }
}

static const char TOO_LARGE[] = "lesion E299: arithmetic overflow", BY_ZERO[] = "lesion: division by zero";

/* The lesion that two numbers must end with, or null and the result. */
static const char *wanted_sum(int64_t left, int64_t right, int64_t *result) {
    return __builtin_add_overflow(left, right, result) ? TOO_LARGE : NULL;
}

static const char *wanted_difference(int64_t left, int64_t right, int64_t *result) {
    return __builtin_sub_overflow(left, right, result) ? TOO_LARGE : NULL;
}

static const char *wanted_product(int64_t left, int64_t right, int64_t *result) {
    return __builtin_mul_overflow(left, right, result) ? TOO_LARGE : NULL;
}

static const char *wanted_wrapped(int64_t left, int64_t right, int64_t *result) {
    if (!right) {
        return BY_ZERO;
    }
    *result = left == INT64_MIN && right == -1 ? INT64_MIN : left / right;
    return NULL;
}

static const char *wanted_quotient(int64_t left, int64_t right, int64_t *result) {
    return left == INT64_MIN && right == -1 ? TOO_LARGE : wanted_wrapped(left, right, result);
}

static const char *wanted_rest(int64_t left, int64_t right, int64_t *result) {
    if (!right) {
        return BY_ZERO;
    }
    *result = right == -1 ? 0 : left % right;
    return NULL;
}

static const struct {
    const char *name;
    int64_t (*calculate)(int64_t left, int64_t right);
    const char *(*wanted)(int64_t left, int64_t right, int64_t *result);
} operations[] = {
    {"add", necrosis_rt_add, wanted_sum},
    {"sub", necrosis_rt_sub, wanted_difference},
    {"mul", necrosis_rt_mul, wanted_product},
    {"div", necrosis_rt_div, wanted_quotient},
    {"rem", necrosis_rt_rem, wanted_rest},
    {"div_wrapping", necrosis_rt_div_wrapping, wanted_wrapped},
};
enum { OPERATIONS = sizeof operations / sizeof *operations };

static int operation;
static int64_t left_number, right_number;
static volatile int64_t answer;

static void calculate(void) { answer = operations[operation].calculate(left_number, right_number); }

static jmp_buf caught;
static int catches;

/* Takes the place of the one in the C library, so that lesions can also come back here.
 * There are too many for a process each. */
_Noreturn void exit(int code) {
    if (catches && code == 1) {
        _longjmp(caught, 1);
    }
    fflush(NULL);
    _exit(code);
}

/* Whether the calculation ends with a lesion. */
static int is_refused(void) {
    if (_setjmp(caught)) {
        catches = 0;
        return 1;
    }
    catches = 1;
    calculate();
    catches = 0;
    return 0;
}

/* The second number of a pair: any one, or one whose sum, difference or product with the
 * first is next to the last that fits. */
static int64_t partner(int64_t left, uint64_t random, int way) {
    uint64_t limit = random >> 63 ? (uint64_t)INT64_MIN : (uint64_t)INT64_MAX;
    uint64_t near = (random >> 32) % 3 - 1;
    switch (way) {
    case 0:
        return (int64_t)(limit - (uint64_t)left + near);
    case 1:
        return (int64_t)((uint64_t)left - limit + near);
    case 2:
        return (int64_t)((uint64_t)(left && left != -1 ? (int64_t)limit / left : 0) + near);
    default:
        return (int64_t)random >> (random >> 32) % 64;
    }
}

static void check_arithmetic(void) {
    static const int64_t edges[] = {INT64_MIN, INT64_MAX, 0, 1, -1};
    enum { EDGES = sizeof edges / sizeof *edges, PAIRS = 1000000 };
    int64_t result;
    for (int i = 0; i < EDGES * EDGES; i++) {
        left_number = edges[i / EDGES];
        right_number = edges[i % EDGES];
        for (operation = 0; operation < OPERATIONS; operation++) {
            const char *lesion = operations[operation].wanted(left_number, right_number, &result);
            if (lesion) {
                expect(ends_with(calculate, lesion), operations[operation].name, lesion);
            } else {
                calculate();
                expect(answer == result, operations[operation].name, "another result at the edges");
            }
        }
    }
    /* Nobody reads the lesions of the many pairs. */
    int errors = dup(STDERR_FILENO), nowhere = open("/dev/null", O_WRONLY);
    if (errors < 0 || nowhere < 0 || dup2(nowhere, STDERR_FILENO) < 0) {
        expect(0, "arithmetic", "there is no place for the lesions");
        return;
    }
    int wrong[OPERATIONS] = {0};
    uint64_t state = 1;
    for (int i = 0; i < PAIRS; i++) {
        uint64_t random = random_key(&state);
        left_number = (int64_t)random >> (random >> 32) % 64;
        right_number = partner(left_number, random_key(&state), i % 4);
        for (operation = 0; operation < OPERATIONS; operation++) {
            const char *lesion = operations[operation].wanted(left_number, right_number, &result);
            wrong[operation] += is_refused() ? !lesion : lesion || answer != result;
        }
    }
    dup2(errors, STDERR_FILENO);
    close(errors);
    close(nowhere);
    for (int i = 0; i < OPERATIONS; i++) {
        expect(!wrong[i], operations[i].name, "another end or result for a random pair");
    }
}

/* Values and the counts that they must have. Each has some references from here, and one
 * from every value that holds it. */
enum { NODES = 256, STEPS = 200000 };

typedef struct {
    const void *value;
    uint32_t count;
    uint32_t ours;
    int held[2]; /* The nodes of what it holds, or -1. */
} Node;

static Node nodes[NODES];
static uint64_t seed = 1;

static int below(int limit) {
    seed = seed * UINT64_C(6364136223846793005) + UINT64_C(1442695040888963407);
    return (int)((seed >> 33) % (uint64_t)limit);
}

static void forget(int at) {
    if (at >= 0 && --nodes[at].count == 0) {
        nodes[at].value = NULL;
        forget(nodes[at].held[0]);
        forget(nodes[at].held[1]);
    }
}

/* A live node that takes one more reference, or -1. */
static int hold(void) {
    int at = below(NODES);
    if (!nodes[at].value) {
        return -1;
    }
    necrosis_rt_retain(nodes[at].value);
    nodes[at].count++;
    return at;
}

static void make(int at) {
    Node node = {.count = 1, .ours = 1, .held = {-1, -1}};
    int kind = below(3);
    if (kind == 0) {
        node.value = necrosis_rt_display_int(at);
    } else if (kind == 1) {
        node.held[0] = hold();
        node.value = node.held[0] < 0 ? necrosis_rt_option_wrap(INT, 5)
            : necrosis_rt_option_wrap(OPTION, bits(nodes[node.held[0]].value));
    } else {
        void *record = necrosis_rt_record_new(2);
        for (int i = 0; i < 2; i++) {
            node.held[i] = hold();
            if (node.held[i] >= 0) {
                necrosis_rt_record_set(record, i, RECORD, bits(nodes[node.held[i]].value));
            }
        }
        node.value = record;
    }
    nodes[at] = node;
}

static int counts_match(void) {
    for (int i = 0; i < NODES; i++) {
        if (nodes[i].value && count_of(nodes[i].value) != nodes[i].count) {
            return 0;
        }
    }
    return 1;
}

static void check_model(void) {
    int matched = 1;
    for (int step = 0; matched && step < STEPS; step++) {
        int at = below(NODES);
        if (!nodes[at].value) {
            make(at);
        } else if (below(3) == 0) {
            necrosis_rt_retain(nodes[at].value);
            nodes[at].count++;
            nodes[at].ours++;
        } else if (nodes[at].ours) {
            const void *value = nodes[at].value;
            nodes[at].ours--;
            forget(at);
            necrosis_rt_release(value);
        }
        matched = counts_match();
    }
    expect(matched, "model", "a count is not what it must be");
    for (int i = 0; matched && i < NODES; i++) {
        while (nodes[i].value && nodes[i].ours) {
            const void *value = nodes[i].value;
            nodes[i].ours--;
            forget(i);
            necrosis_rt_release(value);
        }
    }
}

/* One vector, map and queue of the same texts, next to arrays with what they must have. */
enum { TEXTS = 600, PHASE = 7000 };

typedef struct {
    const void *texts[TEXTS];
    uint32_t counts[TEXTS];
    int vector[STEPS], length;
    int map[TEXTS], keys; /* The value of each key, or -1. */
    int queue[STEPS], head, tail;
} Model;

static Model model;

/* A reference to a text, to be given away. */
static uint64_t lend(int at) {
    necrosis_rt_retain(model.texts[at]);
    model.counts[at]++;
    return bits(model.texts[at]);
}

static uint64_t bits_at(int at) {
    return bits(model.texts[at]);
}

static int step_vector(void *vector, int grows) {
    int value = below(TEXTS);
    int index = model.length ? below(model.length) : 0;
    switch (below(5)) {
    case 0:
        if (!model.length) {
            return gives_none(necrosis_rt_vec_get_tagged(vector, 0, TEXT));
        }
        return gives(necrosis_rt_vec_get_tagged(vector, index, TEXT), TEXT, bits_at(model.vector[index]))
            && necrosis_rt_vec_index_bits(vector, index) == bits_at(model.vector[index]);
    case 1:
        if (model.length) {
            necrosis_rt_vec_set(vector, index, lend(value));
            model.counts[model.vector[index]]--;
            model.vector[index] = value;
        }
        break;
    case 2:
        grows = !grows;
        /* fall through */
    default:
        if (grows) {
            necrosis_rt_vec_push_bits(vector, lend(value));
            model.vector[model.length++] = value;
        } else if (model.length) {
            int last = model.vector[--model.length];
            model.counts[last]--;
            return gives(necrosis_rt_vec_pop_tagged(vector, TEXT), TEXT, bits_at(last));
        } else {
            return gives_none(necrosis_rt_vec_pop_tagged(vector, TEXT));
        }
    }
    return necrosis_rt_vec_len(vector) == model.length;
}

static int step_map(void *map) {
    int key = below(TEXTS);
    int value = below(TEXTS);
    if (below(20)) {
        const void *found = necrosis_rt_map_get(map, bits_at(key), TEXT);
        return (model.map[key] < 0 ? gives_none(found) : gives(found, TEXT, bits_at(model.map[key])))
            && necrosis_rt_set_contains(map, bits_at(key)) == (model.map[key] >= 0);
    }
    uint64_t lent = lend(key);
    necrosis_rt_map_insert(map, lent, lend(value));
    if (model.map[key] < 0) {
        model.keys++;
    } else {
        model.counts[key]--;
        model.counts[model.map[key]]--;
    }
    model.map[key] = value;
    return necrosis_rt_map_len(map) == model.keys;
}

static int step_queue(void *queue, int grows) {
    if (below(3) == 0) {
        grows = !grows;
    }
    if (grows) {
        int value = below(TEXTS);
        necrosis_rt_queue_push(queue, lend(value));
        model.queue[model.tail++] = value;
    } else if (model.head == model.tail) {
        return gives_none(necrosis_rt_queue_pop_tagged(queue, TEXT));
    } else {
        int first = model.queue[model.head++];
        int same = gives(necrosis_rt_queue_peek_tagged(queue, TEXT), TEXT, bits_at(first));
        model.counts[first]--;
        return gives(necrosis_rt_queue_pop_tagged(queue, TEXT), TEXT, bits_at(first)) && same;
    }
    return necrosis_rt_queue_len(queue) == model.tail - model.head;
}

static int text_counts_match(void) {
    for (int i = 0; i < TEXTS; i++) {
        if (count_of(model.texts[i]) != model.counts[i]) {
            return 0;
        }
    }
    return 1;
}

static void check_collection_model(void) {
    void *vector = necrosis_rt_vec_new(TEXT);
    void *map = necrosis_rt_map_new(TEXT, TEXT);
    void *queue = necrosis_rt_queue_new(TEXT);
    for (int i = 0; i < TEXTS; i++) {
        model.texts[i] = necrosis_rt_display_int(INT64_C(1000000007) * i);
        model.counts[i] = 1;
        model.map[i] = -1;
    }
    int same = 1;
    int counted = 1;
    for (int step = 0; same && counted && step < STEPS; step++) {
        int grows = step / PHASE % 2 == 0;
        int which = below(3);
        same = which == 0 ? step_vector(vector, grows) : which == 1 ? step_map(map) : step_queue(queue, grows);
        if (step % 1000 == 999) {
            counted = text_counts_match();
        }
    }
    expect(same, "collection-model", "a collection does not have what it must");
    expect(counted, "collection-model", "a count is not what it must be");
    necrosis_rt_release(vector);
    necrosis_rt_release(map);
    necrosis_rt_release(queue);
    for (int i = 0; i < TEXTS; i++) {
        expect(count_of(model.texts[i]) == 1, "collection-model", "a released collection keeps a reference");
        necrosis_rt_release(model.texts[i]);
    }
}

static uint64_t upper_half(uint64_t left, uint64_t right) {
    return (uint64_t)(((unsigned __int128)left * right) >> 64);
}

static void check_times(uint64_t value) {
    static const uint64_t by[] = {2, 8, UINT64_C(1) << 32, UINT64_C(1) << 62, 1, 0, 6, (uint64_t)-8};
    for (int i = 0; i < (int)(sizeof by / sizeof *by); i++) {
        expect((uint64_t)test_times((int64_t)value, i) == value * by[i], "times", "another product");
    }
    expect((uint64_t)test_times_busy((int64_t)value) == value * 369, "times", "it changes other values");
}

static void check_product(uint64_t left, uint64_t right) {
    check_times(left);
    uint64_t other = left * 3 + right;
    uint64_t busy = upper_half(left, right) + upper_half(other, left) * 11 + left * 5 + right * 7 + other;
    expect((uint64_t)test_high((int64_t)left, (int64_t)right) == upper_half(left, right), "high", "another product");
    expect((uint64_t)test_high_same((int64_t)left) == upper_half(left, left), "high", "another square");
    expect((uint64_t)test_high_busy((int64_t)left, (int64_t)right) == busy, "high", "it changes other values");
}

static void check_high(void) {
    static const uint64_t edges[] = {0, 1, 2, UINT64_MAX, UINT64_C(1) << 63, INT64_MAX, UINT64_C(1) << 32,
                                     UINT64_C(0x9E3779B97F4A7C15)};
    enum { EDGES = sizeof edges / sizeof *edges };
    for (int i = 0; i < EDGES * EDGES; i++) {
        check_product(edges[i / EDGES], edges[i % EDGES]);
    }
    for (int i = 0; i < 10000; i++) {
        below(1);
        uint64_t left = seed;
        below(1);
        check_product(left, seed);
    }
}

static int64_t early_last(int64_t a, int64_t b, const int64_t *rest) {
    int64_t turned[] = {rest[1], rest[2], rest[3], rest[4], rest[5], rest[0]};
    return a == b ? rest[5] : early_last(a + 1, b, turned) * 3 + rest[0];
}

/* The sums are in registers that calls keep, for as long as there are enough. */
static void check_early(void) {
    static const int64_t rest[] = {11, -22, 33, -44, 55, -66};
    static const int64_t fib[] = {0, 1, 1, 2, 3, 5, 8, 13, 21, 34};
    int64_t s[8] = {0}, a = 1, b = 2, c = 3, d = 4, e = 5, f = 6, g = 7, h = 8;
    for (int64_t n = 0; n < 10; n++) {
        int32_t written[10] = {0};
        expect(test_early(n) == fib[n] && test_early(-n) == -n, "early", "another number");
        expect(test_early_last(-n, 0, 11, -22, 33, -44, 55, -66) == early_last(-n, 0, rest), "early", "another one of eight");
        test_early_nothing((int64_t)written, n);
        for (int64_t i = 0; i < 10; i++) {
            expect(written[i] == (i < n ? n - i : 0), "early", "another write");
        }
        a += b ^ n, b += c ^ n, c += d ^ n, d += e ^ n, e += f ^ n, f += g ^ n, g += h ^ n, h += a ^ n;
    }
    s[0] = 1, s[1] = 2, s[2] = 3, s[3] = 4, s[4] = 5, s[5] = 6, s[6] = 7, s[7] = 8;
    for (int64_t n = 0; n < 10; n++) {
        for (int i = 0; i < 8; i++) {
            s[i] += s[(i + 1) % 8] ^ n;
        }
    }
    expect(a == s[0] && b == s[1] && c == s[2] && d == s[3] && e == s[4] && f == s[5] && g == s[6] && h == s[7],
           "early", "it changes registers that calls keep");
    expect(test_early_constant(5000000001, 9) == -7 && test_early_constant(5000000000, 9) == 2, "early", "another constant");
    expect(test_early_constant(0, 9) == 9 + 10 + 11 - 7, "early", "another constant");
}

/* A text of this many bytes, which are letters. */
static const char *letters(int64_t length) {
    char *made = (char *)(uintptr_t)necrosis_rt_new_text(length);
    for (int64_t i = 0; i < length; i++) {
        made[8 + i] = (char)('a' + i % 23);
    }
    return made;
}

/* The runtime has no memory for a buffer, and writes each text at once. */
enum { WITHOUT_BUFFER = 3 };
/* The turns make about 1 MB, and one of them has a text that is larger than the buffer. */
enum { OUTPUT_TURNS = 9000, OUTPUT_LARGE = 200000, OUTPUT_MOST = 1 << 21 };

static int64_t output_number(int turn) {
    return turn % 100 ? (turn % 2 ? -1 : 1) * INT64_C(123456789012) * turn : turn % 200 ? INT64_MIN : INT64_MAX;
}

static void print_output(void) {
    for (int turn = 0; turn < OUTPUT_TURNS; turn++) {
        const char *line = letters(turn == OUTPUT_TURNS / 2 ? OUTPUT_LARGE : turn % 90);
        necrosis_rt_print_int(output_number(turn));
        necrosis_rt_print_str(line);
        necrosis_rt_print(line);
        necrosis_rt_print_bool(turn % 3 == 0);
        necrosis_rt_print_char(turn % 2 ? 0x20ac : 'c');
        necrosis_rt_release(line);
    }
}

/* What `print_output` has to write, and how many bytes that are. */
static size_t expected_output(char *found) {
    size_t length = 0;
    for (int turn = 0; turn < OUTPUT_TURNS; turn++) {
        const char *line = letters(turn == OUTPUT_TURNS / 2 ? OUTPUT_LARGE : turn % 90);
        int count = turn == OUTPUT_TURNS / 2 ? OUTPUT_LARGE : turn % 90;
        length += (size_t)snprintf(found + length, OUTPUT_MOST - length, "%" PRId64 "\n%.*s\n%.*s%s\n%s\n", output_number(turn),
                                   count, line + 8, count, line + 8, turn % 3 ? "false" : "true", turn % 2 ? "\u20ac" : "c");
        necrosis_rt_release(line);
    }
    return length;
}

static void on_alarm(int number) {
    (void)number;
}

/* Prints into a pipe whose reader is slow, while signals interrupt each write that waits. */
static void check_slow_reader(int64_t mode, const char *expected, size_t length) {
    int ends[2];
    fflush(stdout);
    if (pipe(ends)) {
        expect(0, "output", "there is no pipe");
        return;
    }
    pid_t child = fork();
    if (child == 0) {
        dup2(ends[1], STDOUT_FILENO);
        close(ends[0]);
        close(ends[1]);
        struct sigaction action = {.sa_handler = on_alarm};
        sigaction(SIGALRM, &action, NULL);
        struct itimerval often = {{0, 300}, {0, 300}};
        setitimer(ITIMER_REAL, &often, NULL);
        necrosis_state[STATE_OUT_MODE / 8] = mode;
        print_output();
        necrosis_rt_exit(7);
    }
    close(ends[1]);
    char *found = malloc(OUTPUT_MOST);
    size_t count = 0;
    ssize_t some = 1;
    for (int turn = 0; some > 0 && count < OUTPUT_MOST; turn++) {
        if (turn % 1000 == 0) {
            usleep(1000);
        }
        size_t most = (size_t)(1 + turn % 13);
        some = read(ends[0], found + count, most < OUTPUT_MOST - count ? most : OUTPUT_MOST - count);
        count += some > 0 ? (size_t)some : 0;
    }
    close(ends[0]);
    int status = 0;
    waitpid(child, &status, 0);
    expect(WIFEXITED(status) && WEXITSTATUS(status) == 7, "output", "the program has another end");
    expect(count == length, "output", "a slow reader gets another number of bytes");
    expect(count == length && !memcmp(found, expected, length), "output", "a slow reader gets other bytes");
    free(found);
}

/* Reads lines, and at last the rest, from a pipe that gets a few bytes at a time, while
 * signals interrupt each read that waits. The runtime in C loses a part of a line here. */
static void check_slow_writer(void) {
    enum { LINES_READ = 300, REST = 3000 };
    int ends[2];
    int input = dup(STDIN_FILENO);
    fflush(stdout);
    if (input < 0 || pipe(ends)) {
        expect(0, "input", "there is no pipe");
        return;
    }
    char *given = malloc(LINES_READ * 100 + REST);
    size_t length = 0;
    const char *words = letters(60);
    for (int i = 0; i < LINES_READ; i++) {
        length += (size_t)snprintf(given + length, 100, "%d %.*s\n", i, i % 60, words + 8);
    }
    necrosis_rt_release(words);
    size_t lines = length;
    for (int i = 0; i < REST; i++) {
        given[length++] = (char)('a' + i % 26);
    }
    pid_t child = fork();
    if (child == 0) {
        close(ends[0]);
        for (size_t at = 0; at < length;) {
            usleep(700);
            size_t most = 1 + at % 97;
            ssize_t some = write(ends[1], given + at, most < length - at ? most : length - at);
            at += some > 0 ? (size_t)some : 0;
        }
        _exit(0);
    }
    dup2(ends[0], STDIN_FILENO);
    close(ends[0]);
    close(ends[1]);
    struct sigaction action = {.sa_handler = on_alarm}, before;
    sigaction(SIGALRM, &action, &before);
    struct itimerval often = {{0, 300}, {0, 300}}, never = {{0, 0}, {0, 0}};
    setitimer(ITIMER_REAL, &often, NULL);
    size_t at = 0;
    int is_same = 1;
    for (int i = 0; is_same && i <= LINES_READ; i++) {
        const void *read = i < LINES_READ ? necrosis_rt_read_line() : necrosis_rt_read_all();
        is_same = necrosis_rt_result_is_ok(read) == 1;
        if (is_same) {
            const char *found = necrosis_rt_result_str(read);
            size_t count = (size_t)*(const int64_t *)(const void *)found;
            is_same = count <= length - at && !memcmp(found + 8, given + at, count) && (i == LINES_READ || found[7 + count] == '\n');
            at += count;
            is_same = is_same && (at == lines) == (i == LINES_READ - 1);
        }
        necrosis_rt_release(read);
    }
    setitimer(ITIMER_REAL, &never, NULL);
    sigaction(SIGALRM, &before, NULL);
    expect(is_same && at == length, "input", "a signal changes what is read");
    dup2(input, STDIN_FILENO);
    close(input);
    if (!is_same) {
        kill(child, SIGKILL);
    }
    waitpid(child, NULL, 0);
    free(given);
}

/* `valid_utf8` of the runtime in C, which defines what a text is. */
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

/* Whether both say the same, for the bytes alone and after `before` letters. */
static int is_same_utf8(const unsigned char *data, size_t length, size_t before) {
    unsigned char *all = malloc(before + length + 1);
    memset(all, 'x', before);
    memcpy(all + before, data, length);
    /* What follows would continue a character. */
    all[before + length] = 0x80;
    int is_same = test_is_utf8(address_of(all), (int64_t)(before + length)) == valid_utf8(all, before + length);
    free(all);
    return is_same;
}

static void check_utf8(void) {
    int differ = 0;
    unsigned char data[32];
    for (int first = 0; first < 256; first++) {
        data[0] = (unsigned char)first;
        differ += !is_same_utf8(data, 1, 0);
        for (int second = 0; second < 256; second++) {
            data[1] = (unsigned char)second;
            differ += !is_same_utf8(data, 2, 0);
            /* Each start of a character of three or four, with tails at the edges. */
            static const unsigned char tails[] = {0x00, 0x7F, 0x80, 0xBF, 0xC0, 0xFF};
            for (size_t i = 0; first >= 0xC0 && i < sizeof tails * sizeof tails; i++) {
                data[2] = tails[i % sizeof tails];
                data[3] = tails[i / sizeof tails];
                differ += !is_same_utf8(data, 3, 0) + !is_same_utf8(data, 4, 0);
            }
        }
    }
    expect(!differ, "utf8", "a short text is valid in only one runtime");
    differ = 0;
    uint64_t state = 1;
    for (int i = 0; i < 1000000; i++) {
        uint64_t random = random_key(&state) >> 16;
        memcpy(data, &random, 4);
        /* Random bytes are seldom valid, so half of them get the marks of a character. */
        if (i % 4 >= 2) {
            data[0] = (unsigned char)(0xE0 | data[0] % 0x18);
            for (int j = 1; j < 4; j++) {
                data[j] = (unsigned char)(0x80 | data[j] % 0x40);
            }
        }
        differ += !is_same_utf8(data, 3 + (size_t)(i % 2), 0);
    }
    expect(!differ, "utf8", "a random text is valid in only one runtime");
    differ = 0;
    /* One byte that is wrong, or a character, at each place around the steps of eight. */
    static const char *const parts[] = {"\x80", "\xc3\xa9", "\xe2\x82\xac", "\xf0\x9f\x98\x80", "\xf0\x9f\x98", "\xff"};
    for (size_t before = 0; before < 40; before++) {
        for (size_t after = 0; after < 20; after++) {
            for (size_t i = 0; i < sizeof parts / sizeof *parts; i++) {
                size_t length = strlen(parts[i]);
                memcpy(data, parts[i], length);
                memset(data + length, 'y', after);
                differ += !is_same_utf8(data, length + after, before);
            }
        }
    }
    expect(!differ, "utf8", "letters around a character change it");
}

static void check_output(void) {
    char *expected = malloc(OUTPUT_MOST);
    size_t length = expected_output(expected);
    expect(length > 1000000 && length < OUTPUT_MOST, "output", "the test has another size");
    check_slow_reader(0, expected, length);
    check_slow_reader(WITHOUT_BUFFER, expected, length);
    free(expected);
}

/* Each write to a socket for packets is a packet, so a reader sees how a message is cut. */
static void check_messages(void) {
    static const int64_t lengths[] = {0, 1, 510, 511, 512, 1000};
    int ends[2];
    int errors = dup(STDERR_FILENO);
    if (errors < 0 || socketpair(AF_UNIX, SOCK_DGRAM, 0, ends)) {
        expect(0, "messages", "there is no socket");
        return;
    }
    dup2(ends[1], STDERR_FILENO);
    for (size_t i = 0; i < sizeof lengths / sizeof *lengths; i++) {
        const char *message = letters(lengths[i]);
        necrosis_rt_eprint_str(message);
        char found[1100];
        ssize_t first = recv(ends[0], found, sizeof found, MSG_DONTWAIT);
        if (lengths[i] < 512) {
            expect(first == lengths[i] + 1, "messages", "a short one is not written at once");
        } else {
            expect(first == lengths[i] && recv(ends[0], found + first, 100, MSG_DONTWAIT) == 1, "messages", "a long one is cut elsewhere");
        }
        expect(!memcmp(found, message + 8, (size_t)lengths[i]) && found[lengths[i]] == '\n', "messages", "another message");
        necrosis_rt_release(message);
    }
    dup2(errors, STDERR_FILENO);
    close(errors);
    close(ends[0]);
    close(ends[1]);
}

enum { FLOAT_TURNS = 1000000, FLOAT_FAILURES = 5 };
static const uint64_t SIGN = UINT64_C(1) << 63, INFINITE = UINT64_C(0x7ff) << 52;
static uint64_t float_seed;
static int float_failures;

static double float_of(uint64_t bits) {
    double value;
    memcpy(&value, &bits, sizeof value);
    return value;
}

static uint64_t bits_of(double value) {
    uint64_t bits;
    memcpy(&bits, &value, sizeof bits);
    return bits;
}

/* The lowest bits of a key repeat soon, and the upper half does not. */
static uint64_t random_bits(uint64_t *state) {
    uint64_t upper = random_key(state) >> 32;
    return upper << 32 | random_key(state) >> 32;
}

/* Counts each failure, and prints the first ones. */
static void float_failure(const char *what, uint64_t left, uint64_t right, const char *found, const char *expected) {
    failures++;
    if (float_failures++ < FLOAT_FAILURES) {
        printf("floats: %s of %016" PRIx64 " and %016" PRIx64 " is %s and not %s (NECROSIS_FLOAT_SEED=%" PRIu64 ")\n",
               what, left, right, found, expected, float_seed);
    }
}

/* C's own text is the measure, but a NaN never shows its sign. */
static void check_float_text(uint64_t bits) {
    char expected[64];
    double value = float_of(bits);
    int length = snprintf(expected, sizeof expected, isnan(value) ? "nan" : "%.17g", value);
    const char *text = necrosis_rt_display_float(bits);
    int64_t found;
    memcpy(&found, text, sizeof found);
    if (found != length || memcmp(text + 8, expected, (size_t)length)) {
        char shown[64];
        snprintf(shown, sizeof shown, "%.*s", found < 0 || found > 40 ? 40 : (int)found, text + 8);
        float_failure("the text", bits, 0, shown, expected);
    }
    necrosis_rt_release(text);
}

/* A number and both of its neighbors, with either sign. */
static void check_float_texts(double value) {
    for (uint64_t next = bits_of(value) - (value != 0); next <= bits_of(value) + 1; next++) {
        check_float_text(next);
        check_float_text(next | SIGN);
    }
}

/* The bits are the same too, so that a zero has the right sign. */
static void check_float_rem(uint64_t left, uint64_t right) {
    double expected = fmod(float_of(left), float_of(right));
    uint64_t found = necrosis_rt_float_rem(left, right);
    if (isnan(expected) ? !isnan(float_of(found)) : found != bits_of(expected)) {
        char shown[40], wanted[40];
        snprintf(shown, sizeof shown, "%a", float_of(found));
        snprintf(wanted, sizeof wanted, "%a", expected);
        float_failure("the remainder", left, right, shown, wanted);
    }
}

static void check_floats(void) {
    static const uint64_t edges[] = {
        0, 1, 2, (UINT64_C(1) << 52) - 1, UINT64_C(1) << 52, (UINT64_C(1) << 52) + 1, /* the least ones */
        UINT64_C(0x3fb999999999999a), UINT64_C(0x3fefffffffffffff), UINT64_C(0x3ff0000000000000), UINT64_C(0x3ff8000000000000),
        UINT64_C(0x4000000000000000), UINT64_C(0x4008000000000000), UINT64_C(0x433fffffffffffff), UINT64_C(0x4340000000000000),
        UINT64_C(0x7feffffffffffffe), UINT64_C(0x7fefffffffffffff), /* the greatest one */
        UINT64_C(0x7ff0000000000000), UINT64_C(0x7ff0000000000001), UINT64_C(0x7ff8000000000000), UINT64_C(0x7fffffffffffffff),
    };
    enum { EDGES = sizeof edges / sizeof *edges };
    const char *given = getenv("NECROSIS_FLOAT_SEED");
    float_seed = given ? strtoull(given, NULL, 10) : (uint64_t)time(NULL);
    uint64_t state = float_seed;
    float_failures = 0;
    for (int i = 0; i < EDGES * EDGES * 4; i++) {
        uint64_t left = edges[i / 4 / EDGES] | (i & 1 ? SIGN : 0);
        uint64_t right = edges[i / 4 % EDGES] | (i & 2 ? SIGN : 0);
        check_float_text(left);
        check_float_rem(left, right);
    }
    for (int power = -1074; power < 1024; power++) {
        check_float_texts(ldexp(1, power));
    }
    for (int power = -324; power <= 308; power++) {
        char number[16];
        snprintf(number, sizeof number, "1e%d", power);
        check_float_texts(strtod(number, NULL));
    }
    for (int i = 0; i < FLOAT_TURNS; i++) {
        check_float_text(random_bits(&state));
    }
    /* Numbers of the usual size. Many have 18 digits with a five at the end, which is
     * just between two texts, and those with few bits have short texts. */
    for (int i = 0; i < FLOAT_TURNS; i++) {
        /* First the shift: C does not say which of two calls in one expression comes first. */
        uint64_t shift = i % 4 ? 11 : 11 + random_bits(&state) % 53;
        uint64_t whole = random_bits(&state) >> shift;
        int power = i % 2 ? -(int)(random_bits(&state) % 6) : (int)(random_bits(&state) % 140) - 100;
        check_float_text(bits_of(ldexp((double)whole, power)));
    }
    for (int i = 0; i < FLOAT_TURNS; i++) {
        uint64_t left = random_bits(&state), right = random_bits(&state);
        uint64_t exponent = (left & ~SIGN) >> 52, less = random_bits(&state) % 40;
        if (i % 2) {
            /* Exponents near each other, and mantissas with few bits, so that zeros come out. */
            exponent = exponent + 2 > less ? (exponent + 2 - less) & 0x7ff : 0;
            right = (right & ~INFINITE) | exponent << 52;
        }
        if (i % 8 == 1) {
            left &= ~((UINT64_C(1) << 48) - 1);
            right &= ~((UINT64_C(1) << 50) - 1);
        }
        check_float_rem(left, right);
    }
}

/* ------------------------------------------------------------ regions, owners */

/* As in the runtime: the pages of a region, then the least size of a page. */
typedef struct {
    int64_t pages;
    int64_t least;
} TestRegion;

/* The addresses that a region gives are multiples of this. In C it depends on the system. */
static int64_t region_unit = 16;

/* The most memory that this program has had so far, in bytes. */
static int64_t most_memory(void) {
    struct rusage used;
    getrusage(RUSAGE_SELF, &used);
#ifdef __APPLE__
    return used.ru_maxrss;
#else
    return used.ru_maxrss * 1024;
#endif
}

/* Whether work that takes this many bytes each time gives them back. A sanitizer keeps what
   is given back for a while, so that it cannot be seen there. */
static int gives_back(void (*work)(void), int64_t size) {
#ifdef NECROSIS_DEBUG_ALLOC
    (void)size;
    work();
    return 1;
#else
    enum { ROOM = 64 << 20 };
    int64_t before = most_memory();
    for (int64_t taken = 0; taken < before + 2 * ROOM; taken += size) {
        work();
    }
    return most_memory() < before + ROOM;
#endif
}

static void take_region_too_large(void) {
    TestRegion region = {0, 16};
    necrosis_rt_region_take(address_of(&region), -1);
}

static void take_region_refused(void) {
    TestRegion region = {0, 16};
    necrosis_rt_region_take(address_of(&region), INT64_MAX / 2);
}

/* The bytes of the page that are used make this more than a number can count. */
static void take_region_wrapped(void) {
    TestRegion region = {0, 128};
    necrosis_rt_region_take(address_of(&region), 64);
    necrosis_rt_region_take(address_of(&region), INT64_MAX - 63);
}

static const int64_t REGION_SIZES[] = {0, 1, 15, 16, 17, 256, 257, 100000};
enum { REGION_COUNT = sizeof REGION_SIZES / sizeof *REGION_SIZES, REGION_TURNS = 3 };

/* Each part of the region is filled, and none may change another. */
static void check_region(int64_t least, int is_backwards) {
    TestRegion region = {0, least};
    unsigned char *parts[REGION_COUNT * REGION_TURNS];
    int64_t sizes[REGION_COUNT * REGION_TURNS];
    int count = REGION_COUNT * REGION_TURNS;
    for (int i = 0; i < count; i++) {
        sizes[i] = REGION_SIZES[is_backwards ? REGION_COUNT - 1 - i % REGION_COUNT : i % REGION_COUNT];
        parts[i] = (unsigned char *)(uintptr_t)necrosis_rt_region_take(address_of(&region), sizes[i]);
        expect(parts[i] && address_of(parts[i]) % region_unit == 0, "regions", "an address is not aligned");
        memset(parts[i], i + 1, (size_t)sizes[i]);
    }
    expect(region.pages && region.least == least, "regions", "the region has no page or another least size");
    for (int i = 0; i < count; i++) {
        int64_t same = 0;
        while (same < sizes[i] && parts[i][same] == i + 1) {
            same++;
        }
        expect(same == sizes[i], "regions", "two parts share memory");
    }
    necrosis_rt_region_give(address_of(&region));
}

/* What fits into the first page comes from there, one part after the other. */
static void check_region_page(void) {
    TestRegion region = {0, 128};
    int64_t first = necrosis_rt_region_take(address_of(&region), 1);
    int64_t page = region.pages;
    expect(necrosis_rt_region_take(address_of(&region), region_unit + 1) == first + region_unit, "regions", "the second part is not after the first");
    expect(necrosis_rt_region_take(address_of(&region), 128 - 3 * region_unit) == first + 3 * region_unit, "regions", "a part that just fits is elsewhere");
    expect(region.pages == page, "regions", "a page with room is not used");
    necrosis_rt_region_take(address_of(&region), 0);
    expect(region.pages == page, "regions", "no bytes take a page");
    necrosis_rt_region_take(address_of(&region), 1);
    expect(region.pages != page, "regions", "a full page is used");
    necrosis_rt_region_give(address_of(&region));
}

/* A region that gave its memory back has none, so it can give again, and take again. */
static void check_region_again(void) {
    TestRegion region = {0, 128};
    necrosis_rt_region_take(address_of(&region), 100);
    necrosis_rt_region_take(address_of(&region), 1000);
    necrosis_rt_region_give(address_of(&region));
    expect(region.pages == 0 && region.least == 128, "regions", "a region keeps a page that it gave back");
    if (region.pages) {
        return; /* The rest would use memory that is gone. */
    }
    necrosis_rt_region_give(address_of(&region));
    unsigned char *first = (unsigned char *)(uintptr_t)necrosis_rt_region_take(address_of(&region), 100);
    unsigned char *other = (unsigned char *)(uintptr_t)necrosis_rt_block_take(160);
    memset(first, 1, 100);
    memset(other, 2, 160);
    expect(first[0] == 1 && first[99] == 1, "regions", "a region gives memory that is not its own");
    necrosis_rt_block_give(address_of(other), 160);
    necrosis_rt_region_give(address_of(&region));
}

static void fill_region(void) {
    TestRegion region = {0, 224};
    for (int i = 0; i < REGION_COUNT; i++) {
        memset((void *)(uintptr_t)necrosis_rt_region_take(address_of(&region), REGION_SIZES[i]), 1, (size_t)REGION_SIZES[i]);
    }
    necrosis_rt_region_give(address_of(&region));
}

static void fill_small_region(void) {
    TestRegion region = {0, 224};
    for (int i = 0; i < 4; i++) {
        memset((void *)(uintptr_t)necrosis_rt_region_take(address_of(&region), 200), 1, 200);
    }
    necrosis_rt_region_give(address_of(&region));
}

static void check_regions(void) {
    static const int64_t least[] = {1, 16, 224, 256, 1000000};
    for (size_t i = 0; i < sizeof least / sizeof *least; i++) {
        check_region(least[i], 0);
        check_region(least[i], 1);
    }
    check_region_page();
    check_region_again();
    TestRegion empty = {0, 256};
    necrosis_rt_region_give(address_of(&empty));
    expect(ends_with(take_region_too_large, "lesion: native allocation is too large"), "regions", "a size that is too large has another end");
    expect(ends_with(take_region_refused, "lesion: native allocation failed"), "regions", "a refusal has another end");
    expect(ends_with(take_region_wrapped, "lesion: native allocation failed"), "regions", "a size that wraps has another end");
    expect(gives_back(fill_region, 100000), "regions", "the pages of a region stay");
    expect(gives_back(fill_small_region, 800), "regions", "the small pages of a region stay");
}

/* A record with a number, a text, and an option in an option in a result. */
static uint64_t nested(int64_t value) {
    const void *inner = necrosis_rt_option_wrap(TEXT, text(-value));
    const void *middle = necrosis_rt_option_wrap(OPTION, bits(inner));
    const void *outer = necrosis_rt_option_wrap(OPTION, bits(middle));
    void *record = necrosis_rt_record_new(3);
    necrosis_rt_record_set(record, 0, INT, (uint64_t)value);
    necrosis_rt_record_set(record, 1, TEXT, text(value));
    necrosis_rt_record_set(record, 2, RESULT, bits(necrosis_rt_result_wrap(OPTION, bits(outer))));
    return bits(record);
}

static const void *value_at(uint64_t bits) {
    return (const void *)(uintptr_t)bits;
}

static int is_text(uint64_t found, int64_t value) {
    uint64_t wanted = text(value);
    int same = necrosis_rt_str_equal(value_at(found), value_at(wanted)) != 0;
    necrosis_rt_release(value_at(wanted));
    return same;
}

/* The pair of a tag and what has it, in a result or an option with an object of its own. */
static uint64_t pair_at(const void *value, int64_t tag) {
    uint64_t pair[2];
    memcpy(pair, value, sizeof pair);
    return pair[0] == (uint64_t)tag ? pair[1] : 0;
}

static int is_nested(uint64_t found, int64_t value) {
    void *record = (void *)(uintptr_t)found;
    if (necrosis_rt_record_get(record, 0, INT) != (uint64_t)value || !is_text(necrosis_rt_record_get(record, 1, TEXT), value)) {
        return 0;
    }
    const void *outer = value_at(pair_at(value_at(necrosis_rt_record_get(record, 2, RESULT)), OPTION));
    const void *middle = outer ? value_at(necrosis_rt_option_payload(outer, OPTION)) : NULL;
    const void *inner = middle ? value_at(necrosis_rt_option_payload(middle, OPTION)) : NULL;
    return inner && is_text(necrosis_rt_option_payload(inner, TEXT), -value);
}

/* A value with this tag for each number. Every third option is empty. */
static uint64_t value_of(int64_t tag, int64_t value) {
    if (tag == TEXT) {
        return text(value);
    } else if (tag == RECORD) {
        return nested(value);
    } else if (tag == OPTION) {
        return bits(value % 3 == 0 ? necrosis_rt_option_none() : necrosis_rt_option_wrap(RECORD, nested(value)));
    } else if (tag == RESULT) {
        return bits(value % 2 ? necrosis_rt_result_wrap(RECORD, nested(value)) : necrosis_rt_result_err(value_at(text(value))));
    }
    return (uint64_t)value;
}

static int is_value(int64_t tag, uint64_t found, int64_t value) {
    if (tag == TEXT) {
        return is_text(found, value);
    } else if (tag == RECORD) {
        return is_nested(found, value);
    } else if (tag == OPTION) {
        int is_some = necrosis_rt_option_is_some(value_at(found)) == 1;
        return value % 3 == 0 ? !is_some : is_some && is_nested(necrosis_rt_option_payload(value_at(found), RECORD), value);
    } else if (tag == RESULT) {
        return value % 2 ? is_nested(pair_at(value_at(found), RECORD), value) : is_text(pair_at(value_at(found), -1), value);
    }
    return found == (uint64_t)value;
}

/* Whether a value has this many references, if it has a count that changes. */
static int has_count(int64_t tag, uint64_t value, uint32_t count) {
    return tag == INT || count_of(value_at(value)) == 0x80000000 || count_of(value_at(value)) == count;
}

static const int64_t TAGS[] = {INT, TEXT, RECORD, OPTION, RESULT};
static const int64_t COUNTS[] = {0, 1, 2, 5, 1000};
enum { TAG_COUNT = sizeof TAGS / sizeof *TAGS, COUNT_COUNT = sizeof COUNTS / sizeof *COUNTS };

/* Whether a vector has the first numbers as values with this tag, each with so many references. */
static int is_vector(const void *vector, int64_t tag, int64_t count, uint32_t references) {
    int same = necrosis_rt_vec_len(vector) == count;
    for (int64_t i = 0; same && i < count; i++) {
        uint64_t value = necrosis_rt_vec_index_bits(vector, i);
        same = is_value(tag, value, i) && has_count(tag, value, references);
    }
    return same;
}

static void check_owned_vector(int64_t tag, int64_t count) {
    void *source = necrosis_rt_vec_new(tag);
    for (int64_t i = 0; i < count; i++) {
        necrosis_rt_vec_push_bits(source, value_of(tag, i));
    }
    void *owner = necrosis_rt_own_vector(source);
    void *inside = necrosis_rt_owner_payload(owner);
    expect(is_vector(inside, tag, count, 2), "owners", "an owned vector is another");
    expect(is_vector(source, tag, count, 2), "owners", "to own a vector changes it");
    expect(count_of(source) == 1, "owners", "an owner keeps the vector that it copied");
    /* A push takes over the reference, and moves the values when there is no room. */
    for (int64_t i = count; i < count + 6; i++) {
        necrosis_rt_owned_vector_push(owner, value_of(tag, i));
    }
    expect(necrosis_rt_owner_payload(owner) == inside, "owners", "a push moves what an owner has");
    expect(necrosis_rt_vec_len(source) == count, "owners", "a push on an owner reaches the source");
    if (count) {
        necrosis_rt_vec_set(source, 0, value_of(tag, 7));
        expect(is_value(tag, necrosis_rt_vec_index_bits(inside, 0), 0), "owners", "a change of the source reaches the owner");
    }
    necrosis_rt_vec_push_bits(source, value_of(tag, 8));
    necrosis_rt_release(source);
    expect(is_vector(inside, tag, count + 6, 1), "owners", "an owned vector does not outlive its source");
    void *read = necrosis_rt_read_owned_vector(owner);
    expect(is_vector(read, tag, count + 6, 2) && count_of(read) == 1, "owners", "a vector that is read is another");
    necrosis_rt_vec_push_bits(read, value_of(tag, count + 6));
    necrosis_rt_vec_set(read, 0, value_of(tag, 7));
    expect(is_value(tag, necrosis_rt_vec_index_bits(inside, 0), 0), "owners", "a change of what is read reaches the owner");
    necrosis_rt_drop_owned(owner);
    necrosis_rt_vec_set(read, 0, value_of(tag, 0));
    expect(is_vector(read, tag, count + 7, 1), "owners", "a vector that was read does not outlive its owner");
    necrosis_rt_release(read);

    owner = necrosis_rt_new_owned_vector(tag);
    for (int64_t i = 0; i < count; i++) {
        necrosis_rt_owned_vector_push(owner, value_of(tag, i));
    }
    expect(is_vector(necrosis_rt_owner_payload(owner), tag, count, 1), "owners", "a new owned vector is another");
    int64_t room = count ? 4 : 0, capacity;
    while (room < count) {
        room *= 2;
    }
    memcpy(&capacity, (char *)necrosis_rt_owner_payload(owner) + 8, sizeof capacity);
    expect(capacity == room, "owners", "an owned vector has another capacity");
    necrosis_rt_drop_owned(owner);
}

/* Keys that are texts or numbers, which crowd if there are many. */
static uint64_t key_of(int64_t tag, int64_t value) {
    return tag == TEXT ? text(value) : (uint64_t)value * CROWDING;
}

static int is_map(void *map, int64_t key_tag, int64_t tag, int64_t count, uint32_t references) {
    int same = necrosis_rt_map_len(map) == count;
    for (int64_t i = 0; same && i < count; i++) {
        uint64_t key = key_of(key_tag, i), value = 0;
        same = necrosis_rt_map_find(map, key, &value) == 1 && is_value(tag, value, i) && has_count(tag, value, references);
        if (key_tag == TEXT) {
            necrosis_rt_release(value_at(key));
        }
    }
    uint64_t absent = key_of(key_tag, count);
    same &= !necrosis_rt_set_contains(map, absent);
    if (key_tag == TEXT) {
        necrosis_rt_release(value_at(absent));
    }
    return same;
}

static void check_owned_map(int64_t key_tag, int64_t tag, int64_t count) {
    void *source = necrosis_rt_map_new(key_tag, tag);
    for (int64_t i = 0; i < count; i++) {
        necrosis_rt_map_insert(source, key_of(key_tag, i), value_of(tag, i));
    }
    void *owner = necrosis_rt_own_map(source);
    void *inside = necrosis_rt_owner_payload(owner);
    expect(is_map(inside, key_tag, tag, count, 2), "owners", "an owned map is another");
    expect(is_map(source, key_tag, tag, count, 2), "owners", "to own a map changes it");
    expect(crowded_field(inside) == crowded_field(source), "owners", "an owned map has another hash");
    for (int64_t i = count; i < count + 20; i++) {
        necrosis_rt_map_insert(inside, key_of(key_tag, i), value_of(tag, i));
    }
    expect(necrosis_rt_map_len(source) == count, "owners", "a new key of an owner reaches the source");
    if (count) {
        necrosis_rt_map_insert(source, key_of(key_tag, 0), value_of(tag, 7));
    }
    necrosis_rt_map_insert(source, key_of(key_tag, count + 30), value_of(tag, 1));
    necrosis_rt_release(source);
    expect(is_map(inside, key_tag, tag, count + 20, 1), "owners", "an owned map does not outlive its source");
    void *read = necrosis_rt_read_owned_map(owner);
    expect(is_map(read, key_tag, tag, count + 20, 2) && count_of(read) == 1, "owners", "a map that is read is another");
    for (int64_t i = count + 20; i < count + 60; i++) {
        necrosis_rt_map_insert(read, key_of(key_tag, i), value_of(tag, i));
    }
    expect(necrosis_rt_map_len(inside) == count + 20, "owners", "a new key of what is read reaches the owner");
    necrosis_rt_drop_owned(owner);
    expect(is_map(read, key_tag, tag, count + 60, 1), "owners", "a map that was read does not outlive its owner");
    necrosis_rt_release(read);

    owner = necrosis_rt_new_owned_map(key_tag, tag);
    for (int64_t i = 0; i < count; i++) {
        necrosis_rt_map_insert(necrosis_rt_owner_payload(owner), key_of(key_tag, i), value_of(tag, i));
    }
    expect(is_map(necrosis_rt_owner_payload(owner), key_tag, tag, count, 1), "owners", "a new owned map is another");
    necrosis_rt_drop_owned(owner);
}

/* Takes the values of a queue out, which are the numbers from `first` on. */
static int empties(void *queue, int64_t tag, int64_t first, int64_t count, uint32_t references) {
    int same = necrosis_rt_queue_len(queue) == count;
    for (int64_t i = first; same && i < first + count; i++) {
        uint64_t value = 0;
        same = necrosis_rt_queue_take(queue, &value) == 1 && is_value(tag, value, i) && has_count(tag, value, references);
        if (tag != INT) {
            necrosis_rt_release(value_at(value));
        }
    }
    return same && necrosis_rt_queue_len(queue) == 0;
}

/* The first `gone` values have left the queue, so that its values go around the end. */
static void check_owned_queue(int64_t tag, int64_t count, int64_t gone) {
    void *source = necrosis_rt_queue_new(tag);
    for (int64_t i = 0; i < gone + count; i++) {
        necrosis_rt_queue_push(source, value_of(tag, i));
        if (i >= count) {
            uint64_t value;
            necrosis_rt_queue_take(source, &value);
            if (tag != INT) {
                necrosis_rt_release(value_at(value));
            }
        }
    }
    void *owner = necrosis_rt_own_queue(source);
    void *other = necrosis_rt_own_queue(source);
    void *inside = necrosis_rt_owner_payload(owner);
    expect(necrosis_rt_queue_len(source) == count && count_of(source) == 1, "owners", "to own a queue changes it");
    necrosis_rt_queue_push(source, value_of(tag, 1));
    expect(necrosis_rt_queue_len(inside) == count, "owners", "a push on the source reaches the owner");
    for (int64_t i = gone + count; i < gone + count + 20; i++) {
        necrosis_rt_queue_push(inside, value_of(tag, i));
    }
    necrosis_rt_release(source);
    expect(empties(necrosis_rt_owner_payload(other), tag, gone, count, 2), "owners", "an owned queue is another");
    necrosis_rt_drop_owned(other);
    void *read = necrosis_rt_read_owned_queue(owner);
    expect(count_of(read) == 1, "owners", "a queue that is read has another count");
    expect(empties(read, tag, gone, count + 20, 2), "owners", "a queue that is read is another");
    necrosis_rt_release(read);
    read = necrosis_rt_read_owned_queue(owner);
    necrosis_rt_drop_owned(owner);
    for (int64_t i = gone + count + 20; i < gone + count + 40; i++) {
        necrosis_rt_queue_push(read, value_of(tag, i));
    }
    expect(empties(read, tag, gone, count + 40, 1), "owners", "a queue that was read does not outlive its owner");
    necrosis_rt_release(read);

    owner = necrosis_rt_new_owned_queue(tag);
    inside = necrosis_rt_owner_payload(owner);
    for (int64_t i = 0; i < count; i++) {
        necrosis_rt_queue_push(inside, value_of(tag, i));
    }
    expect(empties(inside, tag, 0, count, 1), "owners", "a new owned queue is another");
    for (int64_t i = 0; i < 3; i++) {
        necrosis_rt_queue_push(inside, value_of(tag, i));
    }
    necrosis_rt_drop_owned(owner);
}

static void check_owned_text(int64_t length) {
    char *source = (char *)(uintptr_t)necrosis_rt_new_text(length);
    int64_t found;
    memcpy(&found, source, sizeof found);
    expect(found == length && !source[8 + length] && count_of(source) == 1, "owners", "a new text has another length, end or count");
    for (int64_t i = 0; i < length; i++) {
        /* One of the bytes is zero, which does not end a text. */
        source[8 + i] = (char)(i * 7);
    }
    void *owner = necrosis_rt_own_str(source);
    char *inside = necrosis_rt_owner_payload(owner);
    expect(inside != source && !memcmp(inside, source, (size_t)length + 9), "owners", "an owned text is another");
    expect(count_of(source) == 1, "owners", "an owner keeps the text that it copied");
    char *read = (char *)(uintptr_t)necrosis_rt_read_owned_str(owner);
    expect(read != inside && count_of(read) == 1, "owners", "a text that is read is not new");
    necrosis_rt_drop_owned(owner);
    expect(!memcmp(read, source, (size_t)length + 9), "owners", "a text that is read is another");
    necrosis_rt_release(read);
    necrosis_rt_release(source);
}

static uint16_t class_of(int64_t value) {
    uint16_t found;
    memcpy(&found, (const char *)(uintptr_t)value - 10, sizeof found);
    return found;
}

/* A new text takes a block by a way of its own, which must give it the class that another
   value of its size has. The first text has a block that waited. */
static void check_text_blocks(void) {
    for (int64_t length = 0; length < 300; length++) {
        int64_t other = necrosis_rt_object_new(length + 9, PLAIN);
        uint16_t expected = class_of(other);
        necrosis_rt_release((const void *)(uintptr_t)other);
        int64_t first = necrosis_rt_new_text(length);
        int64_t second = necrosis_rt_new_text(length);
        expect(class_of(first) == expected && class_of(second) == expected, "owners", "a new text has a block of another class");
        necrosis_rt_release((const void *)(uintptr_t)first);
        necrosis_rt_release((const void *)(uintptr_t)second);
    }
}

static void make_text_too_large(void) {
    necrosis_rt_new_text(-1);
}

/* No text has this length, so this one is made by hand. */
static void own_text_too_large(void) {
    static const int64_t text[2] = {-1, 0};
    necrosis_rt_own_str(text);
}

/* An owner with too little memory would have some of the one after it. */
static void check_owners_together(void) {
    enum { OWNERS = 100 };
    void *some[OWNERS];
    for (int64_t length = 0; length < 300; length++) {
        char *source = (char *)(uintptr_t)necrosis_rt_new_text(length);
        memset(source + 8, 'n', (size_t)length);
        for (int i = 0; i < OWNERS; i++) {
            some[i] = necrosis_rt_own_str(source);
        }
        for (int i = 0; i < OWNERS; i++) {
            expect(!memcmp(necrosis_rt_owner_payload(some[i]), source, (size_t)length + 9), "owners", "two owners share memory");
        }
        for (int i = 0; i < OWNERS; i++) {
            necrosis_rt_drop_owned(some[i]);
        }
        necrosis_rt_release(source);
    }
}

static void check_owned_record(void) {
    for (int64_t count = 0; count < 40; count++) {
        void *source = necrosis_rt_record_new(count);
        /* The last field stays without a value. */
        for (int64_t i = 0; i + 1 < count; i++) {
            necrosis_rt_record_set(source, i, TAGS[i % TAG_COUNT], value_of(TAGS[i % TAG_COUNT], i));
        }
        void *owner = necrosis_rt_own_record(source);
        void *inside = necrosis_rt_owner_payload(owner);
        void *read = necrosis_rt_read_owned_record(owner);
        expect(count_of(source) == 1 && count_of(read) == 1, "owners", "a record has another count");
        expect(inside != source && read != inside && read != source, "owners", "a record is not copied");
        void *const records[] = {source, inside, read};
        for (uint32_t left = 3; left; left--) {
            void *record = records[3 - left];
            int64_t length;
            memcpy(&length, record, sizeof length);
            int same = length == count;
            for (int64_t i = 0; same && i + 1 < count; i++) {
                uint64_t value = necrosis_rt_record_get(record, i, TAGS[i % TAG_COUNT]);
                same = is_value(TAGS[i % TAG_COUNT], value, i) && has_count(TAGS[i % TAG_COUNT], value, left);
            }
            same &= !count || necrosis_rt_record_get(record, count - 1, 0) == 0;
            expect(same, "owners", "a record is another, or a field has another count");
            if (record == inside) {
                necrosis_rt_drop_owned(owner);
            } else {
                necrosis_rt_release(record);
            }
        }
    }
}

/* An owner of an option has the tag and what the option holds, also if the option has no
   object of its own. So has the option that is read. */
static void check_owned_option(int64_t tag, int64_t value) {
    uint64_t held = value_of(tag, value);
    const void *source = necrosis_rt_option_wrap(tag, held);
    void *owner = necrosis_rt_own_option(source);
    const void *inside = necrosis_rt_owner_payload(owner);
    expect(inside != source && pair_at(inside, tag) == held && has_count(tag, held, 2), "owners", "an owned option is another");
    const void *read = necrosis_rt_read_owned_option(owner);
    expect(read != inside && count_of(read) == 1 && pair_at(read, tag) == held, "owners", "an option that is read is another");
    expect(has_count(tag, held, 3), "owners", "what an option holds has another count");
    necrosis_rt_release(source);
    necrosis_rt_drop_owned(owner);
    expect(necrosis_rt_option_is_some(read) == 1 && necrosis_rt_option_payload(read, tag) == held, "owners", "an option that was read is another");
    expect(is_value(tag, held, value) && has_count(tag, held, 1), "owners", "an option that was read does not outlive its owner");
    necrosis_rt_release(read);
}

static void check_owned_none(void) {
    void *owner = necrosis_rt_own_option(necrosis_rt_option_none());
    const void *read = necrosis_rt_read_owned_option(owner);
    necrosis_rt_drop_owned(owner);
    expect(necrosis_rt_option_is_some(read) == 0, "owners", "an empty option has something");
    expect(count_of(read) == 1, "owners", "an empty option that is read is not new");
    necrosis_rt_release(read);
}

static void check_owned_result(int64_t tag, int64_t value) {
    uint64_t held = value_of(tag == -1 ? TEXT : tag, value);
    const void *source = necrosis_rt_result_wrap(tag, held);
    void *owner = necrosis_rt_own_result(source);
    const void *read = necrosis_rt_read_owned_result(owner);
    expect(pair_at(necrosis_rt_owner_payload(owner), tag) == held && pair_at(read, tag) == held, "owners", "a result is another");
    expect(has_count(tag, held, 3) && count_of(read) == 1 && read != source, "owners", "a result has another count");
    necrosis_rt_release(source);
    necrosis_rt_drop_owned(owner);
    expect(necrosis_rt_result_is_ok(read) == (tag != -1), "owners", "an error is none, or the other way");
    expect(is_value(tag == -1 ? TEXT : tag, held, value) && has_count(tag, held, 1), "owners", "a result does not outlive its owner");
    necrosis_rt_release(read);
}

static void check_owned_bits(void) {
    static const uint64_t some[] = {0, 1, UINT64_MAX, UINT64_C(1) << 63, INT64_MAX};
    for (size_t i = 0; i < sizeof some / sizeof *some; i++) {
        void *owner = necrosis_rt_own_bits(some[i]);
        expect(necrosis_rt_read_owned_bits(owner) == some[i], "owners", "an owned number is another");
        uint64_t *inside = necrosis_rt_owner_payload(owner);
        expect(*inside == some[i], "owners", "an owned number is not in its owner");
        *inside = 7;
        expect(necrosis_rt_read_owned_bits(owner) == 7, "owners", "an owned number does not change");
        necrosis_rt_drop_owned(owner);
    }
}

/* A cleanup drops its owners and releases its values, and none of them has to be there. */
static void check_clean_up(void) {
    necrosis_rt_drop_owned(NULL);
    necrosis_rt_clean_up(NULL, 0, 0);
    const void *kept = necrosis_rt_display_int(12);
    necrosis_rt_retain(kept);
    necrosis_rt_retain(kept);
    void *record = necrosis_rt_record_new(1);
    necrosis_rt_retain(kept);
    necrosis_rt_record_set(record, 0, TEXT, bits(kept));
    void *owner = necrosis_rt_own_record(record);
    expect(count_of(kept) == 5, "owners", "a text does not have five references");
    void *slots[] = {(void *)(uintptr_t)kept, NULL, record, NULL, owner, necrosis_rt_own_bits(1), (void *)(uintptr_t)kept};
    necrosis_rt_clean_up(slots, 3, 3);
    expect(count_of(kept) == 2, "owners", "a cleanup leaves something, or takes too much");
    slots[0] = (void *)(uintptr_t)kept;
    necrosis_rt_clean_up(slots, 1, 0);
    expect(count_of(kept) == 1, "owners", "a cleanup without owners leaves something");
    slots[0] = necrosis_rt_own_str(kept);
    necrosis_rt_clean_up(slots, 0, 1);
    expect(count_of(kept) == 1, "owners", "a cleanup with one owner takes something else");
    necrosis_rt_release(kept);
}

static void find_owner(void) {
    necrosis_rt_check_owners();
}

static void find_value(void) {
    necrosis_rt_check_live();
}

/* Give or take the variable that asks for leaks. The runtime in C asks the C library, and ours
 * looks behind the arguments, so that it gets a list of its own here. */
static void tell_leaks(const char *value) {
    static char own[64];
    static char *with[] = {"program", NULL, "N", "NECROSIS_DEBUG_LEAK=1", "NECROSIS_DEBUG_LEAKSX=1", own, "LAST=1", NULL};
    static char *without[] = {"program", "NECROSIS_DEBUG_LEAKS=1", NULL, "NECROSIS_DEBUG_LEAK=1", "NECROSIS_DEBUG_LEAKSX=1", "XNECROSIS_DEBUG_LEAKS=1", NULL};
    if (value) {
        setenv("NECROSIS_DEBUG_LEAKS", value, 1);
        snprintf(own, sizeof own, "NECROSIS_DEBUG_LEAKS=%s", value);
    } else {
        unsetenv("NECROSIS_DEBUG_LEAKS");
    }
    /* The number of arguments is an `int` of C, whose upper half can be anything. */
    necrosis_state[STATE_ARGUMENT_COUNT / 8] = (value ? 1 : 2) + ((int64_t)7 << 32);
    necrosis_state[STATE_ARGUMENTS / 8] = address_of(value ? with : without);
}

/* `check_owners` sees whether there are owners, in whatever order they go. */
static void check_leaks(void) {
    static const char owners_left[] = "lesion: native owners survived scope cleanup";
    static const char values_left[] = "lesion: native values survived program exit";
    static const int orders[][3] = {{0, 1, 2}, {0, 2, 1}, {1, 0, 2}, {1, 2, 0}, {2, 0, 1}, {2, 1, 0}};
    for (size_t i = 0; i < sizeof orders / sizeof *orders; i++) {
        void *some[3];
        for (int j = 0; j < 3; j++) {
            some[j] = necrosis_rt_own_bits((uint64_t)j);
        }
        for (int j = 0; j < 3; j++) {
            tell_leaks(NULL);
            necrosis_rt_check_owners();
            expect(necrosis_rt_read_owned_bits(some[orders[i][j]]) == (uint64_t)orders[i][j], "leaks", "an owner has something else");
            if (i == 0 || j == 2) {
                tell_leaks("");
                expect(ends_with(find_owner, owners_left), "leaks", "an owner that is left is not found");
            }
            necrosis_rt_drop_owned(some[orders[i][j]]);
        }
        tell_leaks("1");
        necrosis_rt_check_owners();
    }
    const void *kept = necrosis_rt_option_wrap(INT, 1);
    expect(ends_with(find_value, values_left), "leaks", "a value that is left is not found");
    tell_leaks(NULL);
    necrosis_rt_check_live();
    necrosis_rt_release(kept);
}

static void own_and_drop(void) {
    void *vector = necrosis_rt_new_owned_vector(INT);
    for (uint64_t i = 0; i < 100; i++) {
        necrosis_rt_owned_vector_push(vector, i);
    }
    void *map = necrosis_rt_new_owned_map(INT, INT);
    for (uint64_t i = 0; i < 100; i++) {
        necrosis_rt_map_insert(necrosis_rt_owner_payload(map), i, i);
    }
    necrosis_rt_drop_owned(vector);
    necrosis_rt_drop_owned(map);
}

static void own_small(void) {
    necrosis_rt_drop_owned(necrosis_rt_own_bits(1));
    void *queue = necrosis_rt_new_owned_queue(INT);
    necrosis_rt_queue_push(necrosis_rt_owner_payload(queue), 1);
    necrosis_rt_drop_owned(queue);
}

/* The first option of a long chain is what an owner has. */
static void check_owned_chain(void) {
    const void *chain = necrosis_rt_option_wrap(INT, 7);
    for (int i = 0; i < 300000; i++) {
        chain = necrosis_rt_option_wrap(OPTION, bits(chain));
    }
    void *owner = necrosis_rt_own_option(chain);
    necrosis_rt_release(chain);
    necrosis_rt_drop_owned(owner);
}

static void check_owners(void) {
    for (int i = 0; i < TAG_COUNT; i++) {
        for (int j = 0; j < COUNT_COUNT; j++) {
            check_owned_vector(TAGS[i], COUNTS[j]);
            check_owned_map(INT, TAGS[i], COUNTS[j]);
            check_owned_map(TEXT, TAGS[i], COUNTS[j]);
            check_owned_queue(TAGS[i], COUNTS[j], 0);
            check_owned_queue(TAGS[i], COUNTS[j], 3);
        }
        for (int64_t value = 0; value < 4; value++) {
            check_owned_option(TAGS[i], value);
            check_owned_result(TAGS[i], value);
        }
    }
    static const int64_t lengths[] = {0, 1, 7, 8, 199, 200, 201, 100000};
    for (size_t i = 0; i < sizeof lengths / sizeof *lengths; i++) {
        check_owned_text(lengths[i]);
    }
    check_text_blocks();
    expect(ends_with(make_text_too_large, "lesion: string is too large"), "owners", "a text that is too large has another end");
    expect(ends_with(own_text_too_large, "lesion: owned string is too large"), "owners", "an owned text that is too large has another end");
    check_owners_together();
    check_owned_result(-1, 5);
    check_owned_record();
    check_owned_none();
    check_owned_bits();
    check_owned_chain();
    check_clean_up();
    expect(gives_back(own_and_drop, 2000), "owners", "the memory of owned collections stays");
    expect(gives_back(own_small, 100), "owners", "the memory of small owners stays");
}

static int run(void (*const *checks)(void), size_t count) {
    for (size_t i = 0; i < count; i++) {
        checks[i]();
    }
    if (failures) {
        return 1;
    }
    tell_leaks("1");
    necrosis_rt_check_owners();
    necrosis_rt_check_live();
    printf("memory: %zu checks\n", count);
    return 0;
}

static int check(void) {
    static void (*const checks[])(void) = {
        check_state, check_access, check_reuse, check_chain, check_shared, check_kinds, check_read_bytes, check_model,
        check_edges, check_untouched, check_too_large, check_none, check_direct_options, check_results, check_empty_record,
        check_lesions, check_vectors, check_number_keys, check_text_keys, check_marks, check_maps, check_queues,
        check_collection_lesions, check_collection_model, check_growth, check_resize, check_crowds,
        check_changed_maps, check_high, check_early, check_memory_lesions, check_arithmetic, check_floats, check_output, check_messages, check_slow_writer, check_utf8,
        check_regions, check_owners, check_leaks,
    };
    return run(checks, sizeof checks / sizeof *checks);
}

static int check_whole_c(void) {
    region_unit = _Alignof(max_align_t);
    static void (*const checks[])(void) = {
        check_vectors, check_read_bytes, check_number_keys, check_text_keys, check_marks, check_maps, check_queues,
        check_collection_lesions, check_collection_model, check_growth, check_crowds, check_changed_maps,
        check_memory_lesions, check_arithmetic, check_floats, check_regions, check_owners, check_leaks,
    };
    return run(checks, sizeof checks / sizeof *checks);
}

static double now(void) {
    struct timespec time;
    clock_gettime(CLOCK_MONOTONIC, &time);
    return (double)time.tv_sec * 1e9 + (double)time.tv_nsec;
}

static const void *shared_option;
static void *shared_record;
static volatile uint64_t sink;

static void count_up_and_down(void) {
    necrosis_rt_retain(shared_option);
    necrosis_rt_release(shared_option);
}

static void new_option(void) {
    necrosis_rt_release(necrosis_rt_option_wrap(INT, 1));
}

static void new_record(void) {
    void *record = necrosis_rt_record_new(4);
    for (int i = 0; i < 4; i++) {
        necrosis_rt_record_set(record, i, INT, 1);
    }
    necrosis_rt_release(record);
}

static void read_field(void) {
    sink = necrosis_rt_record_get(shared_record, 2, INT);
}

static void new_chain(void) {
    const void *chain = necrosis_rt_option_wrap(INT, 0);
    for (int i = 0; i < 100; i++) {
        chain = necrosis_rt_option_wrap(OPTION, bits(chain));
    }
    necrosis_rt_release(chain);
}

/* Each of these collections has as many values as there are places here. */
enum { VALUES = 1024 };
static void *numbers, *number_map, *number_set, *text_set, *number_queue;
static uint64_t text_values[VALUES];
static int64_t turn;

static void read_index(void) {
    sink = necrosis_rt_vec_index_bits(numbers, turn++ % VALUES);
}

static void set_index(void) {
    necrosis_rt_vec_set(numbers, turn++ % VALUES, 5);
}

static void new_vector(void) {
    void *vector = necrosis_rt_vec_new(INT);
    for (uint64_t i = 0; i < 1000; i++) {
        necrosis_rt_vec_push_bits(vector, i);
    }
    necrosis_rt_release(vector);
}

static void push_and_pop(void) {
    necrosis_rt_vec_push_bits(numbers, 1);
    necrosis_rt_release(necrosis_rt_vec_pop_tagged(numbers, INT));
}

static void get_number(void) {
    necrosis_rt_release(necrosis_rt_map_get(number_map, (uint64_t)(turn++ % VALUES), INT));
}

static void find_number(void) {
    sink = (uint64_t)necrosis_rt_set_contains(number_set, (uint64_t)(turn++ % VALUES));
}

static void find_text(void) {
    sink = (uint64_t)necrosis_rt_set_contains(text_set, text_values[turn++ % VALUES]);
}

static void new_map(void) {
    void *map = necrosis_rt_map_new(INT, INT);
    for (uint64_t i = 0; i < 1000; i++) {
        necrosis_rt_map_insert(map, i * 7, i);
    }
    necrosis_rt_release(map);
}

static void queue_push_and_pop(void) {
    necrosis_rt_queue_push(number_queue, 1);
    necrosis_rt_release(necrosis_rt_queue_pop_tagged(number_queue, INT));
}

static void fill_collections(void) {
    numbers = necrosis_rt_vec_new(INT);
    number_map = necrosis_rt_map_new(INT, INT);
    number_set = necrosis_rt_map_new(INT, INT);
    text_set = necrosis_rt_map_new(TEXT, INT);
    number_queue = necrosis_rt_queue_new(INT);
    for (uint64_t i = 0; i < VALUES; i++) {
        necrosis_rt_vec_push_bits(numbers, i);
        necrosis_rt_map_insert(number_map, i, i);
        necrosis_rt_set_insert(number_set, i);
        text_values[i] = text(INT64_C(1000000007) * (int64_t)i);
        necrosis_rt_retain((const void *)(uintptr_t)text_values[i]);
        necrosis_rt_set_insert(text_set, text_values[i]);
        necrosis_rt_queue_push(number_queue, i);
    }
}

/* A line of 28 bytes, without and with its end. */
static const char LINE[] = "a line of twenty-eight bytes\n";
enum { LINE_LENGTH = sizeof LINE - 2, LINE_TURNS = 100000, ROUNDS = 7 };

static uint64_t line_text;

static void print_int(void) {
    necrosis_rt_print_int(1234567);
}

static void print_float(void) {
    necrosis_rt_print_float(bits_of(0.1 + 0.2));
}

static void print_whole_float(void) {
    necrosis_rt_print_float(bits_of(1234567));
}

static void print_large_float(void) {
    necrosis_rt_print_float(bits_of(1e300));
}

static void print_small_float(void) {
    necrosis_rt_print_float(bits_of(1e-300));
}

static void rest_of_floats(void) {
    sink = necrosis_rt_float_rem(bits_of(10.25), bits_of(3));
}

static void print_text(void) {
    necrosis_rt_print_str((const void *)(uintptr_t)line_text);
}

static void new_owned_record(void) {
    void *record = necrosis_rt_record_new(2);
    necrosis_rt_record_set(record, 0, INT, 1);
    /* The record takes over one reference to its text. */
    necrosis_rt_retain((const void *)(uintptr_t)line_text);
    necrosis_rt_record_set(record, 1, TEXT, line_text);
    void *owner = necrosis_rt_own_record(record);
    necrosis_rt_release(record);
    necrosis_rt_drop_owned(owner);
}

static void read_line(void) {
    necrosis_rt_release(necrosis_rt_read_line());
}

static void nothing(void) {}

/* Inlined, so that no call is timed that is not the runtime's. `finish` ends each round. */
static inline __attribute__((always_inline)) double best_of(int64_t turns, void (*work)(void), void (*finish)(void)) {
    double best = 1e18;
    for (int round = 0; round < ROUNDS; round++) {
        double start = now();
        for (int64_t i = 0; i < turns; i++) {
            work();
        }
        finish();
        double each = (now() - start) / (double)turns;
        best = each < best ? each : best;
    }
    return best;
}

static inline __attribute__((always_inline)) void row(const char *name, int64_t turns, void (*work)(void)) {
    printf("%-34s %8.2f ns\n", name, best_of(turns, work, nothing));
}

/* A row whose work prints, to a file. The result goes where the other rows go. Each round
 * writes the buffer too, as that is a part of the work. */
static inline __attribute__((always_inline)) void print_row(const char *name, void (*work)(void)) {
    fflush(stdout);
    necrosis_rt_flush();
    int out = dup(STDOUT_FILENO);
    FILE *file = tmpfile();
    if (out < 0 || !file || dup2(fileno(file), STDOUT_FILENO) < 0) {
        perror(name);
        exit(1);
    }
    double best = best_of(LINE_TURNS, work, necrosis_rt_flush);
    dup2(out, STDOUT_FILENO);
    close(out);
    fclose(file);
    printf("%-34s %8.2f ns\n", name, best);
}

/* Reads lines from a file that has one for each turn of each round. */
static void read_row(const char *name) {
    FILE *file = tmpfile();
    if (!file) {
        perror(name);
        exit(1);
    }
    for (int64_t i = 0; i < ROUNDS * LINE_TURNS; i++) {
        fputs(LINE, file);
    }
    if (fflush(file) || lseek(fileno(file), 0, SEEK_SET) || dup2(fileno(file), STDIN_FILENO) < 0) {
        perror(name);
        exit(1);
    }
    row(name, LINE_TURNS, read_line);
    fclose(file);
}

static int speed(void) {
    /* Full buffering, as for a file, before anything is printed: the rows that print
     * to a file keep the mode that standard output has here. */
    setvbuf(stdout, NULL, _IOFBF, BUFSIZ);
    char *line = (char *)(uintptr_t)necrosis_rt_new_text(LINE_LENGTH);
    memcpy(line + 8, LINE, LINE_LENGTH);
    line_text = bits(line);
    shared_option = necrosis_rt_option_wrap(INT, 5);
    shared_record = necrosis_rt_record_new(4);
    for (int i = 0; i < 4; i++) {
        necrosis_rt_record_set(shared_record, i, INT, (uint64_t)i);
    }
    row("retain and release", 20000000, count_up_and_down);
    row("new option, released", 10000000, new_option);
    row("new record of 4, released", 5000000, new_record);
    row("field of a record", 20000000, read_field);
    row("chain of 100 options, released", 50000, new_chain);
    row("remainder of floats", 10000000, rest_of_floats);
    fill_collections();
    row("read by index", 20000000, read_index);
    row("set by index", 20000000, set_index);
    row("new vector, 1000 pushes, released", 50000, new_vector);
    row("vector push and pop", 10000000, push_and_pop);
    row("map get, number", 10000000, get_number);
    row("set contains, number", 10000000, find_number);
    row("set contains, text", 10000000, find_text);
    row("new map, 1000 inserts, released", 10000, new_map);
    row("queue push and pop", 10000000, queue_push_and_pop);
    print_row("print int", print_int);
    print_row("print float", print_float);
    print_row("print float, whole", print_whole_float);
    print_row("print float, 1e300", print_large_float);
    print_row("print float, 1e-300", print_small_float);
    print_row("print text", print_text);
    row("owned record", 5000000, new_owned_record);
    read_row("read line");
    return 0;
}

int main(int count, char **values) {
    itself = values[0];
    if (count == 2 && !strcmp(values[1], "check")) {
        return check();
    }
    if (count == 2 && !strcmp(values[1], "speed")) {
        return speed();
    }
    if (count == 2 && !strcmp(values[1], "collections")) {
        return check_whole_c();
    }
    fputs("usage: native-memory-rites check|speed|collections\n", stderr);
    return 2;
}
