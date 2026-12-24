/* Checks and times the runtime's memory from C, whichever language it is written in.
 * `native-backend.py --part memory` builds this with a runtime.
 *
 * `check` prints a line for each failure, and `speed` one for each kind of work. */

#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

void necrosis_rt_retain(const void *value);
void necrosis_rt_release(const void *value);
void necrosis_rt_check_live(void);
const void *necrosis_rt_display_int(int64_t value);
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
void necrosis_rt_vec_push_bits(void *vector, uint64_t value);
void *necrosis_rt_map_new(int64_t key_tag, int64_t value_tag);
void necrosis_rt_map_insert(void *map, uint64_t key, uint64_t value);
void *necrosis_rt_queue_new(int64_t tag);
void necrosis_rt_queue_push(void *queue, uint64_t value);
const void *necrosis_rt_queue_pop_tagged(void *queue, int64_t tag);

int64_t necrosis_rt_object_new(int64_t size, int64_t kind);

/* From `native-memory-rites.nc`. */
int64_t test_load_at(int64_t address, int64_t distance);
int64_t test_load(int64_t address, int64_t which);
void test_store_at(int64_t address, int64_t distance, int64_t value);
void test_store(int64_t address, int64_t which, int64_t value);
void test_store_zero(int64_t address);
int64_t test_state(void);
int64_t test_state_twice(int64_t distance);
/* The memory that the runtime has of its own. */
enum { STATE_SIZE = 208, STATE_MALLOC = 160 };
extern int64_t necrosis_state[STATE_SIZE / 8];

/* The kind of a value that holds no others. */
enum { PLAIN = 1 };
enum { INT = 1, TEXT = 3, RECORD = 4, OPTION = 5 };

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
        {open_another_result, "lesion: invalid native Result payload"},
    };
    for (size_t i = 0; i < sizeof ends / sizeof *ends; i++) {
        expect(ends_with(ends[i].work, ends[i].lesion), "lesions", ends[i].lesion);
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

static int check(void) {
    static void (*const checks[])(void) = {
        check_state, check_access, check_reuse, check_chain, check_shared, check_kinds, check_model,
        check_edges, check_untouched, check_too_large, check_none, check_results, check_empty_record,
        check_lesions,
    };
    size_t count = sizeof checks / sizeof *checks;
    for (size_t i = 0; i < count; i++) {
        checks[i]();
    }
    if (failures) {
        return 1;
    }
    setenv("NECROSIS_DEBUG_LEAKS", "1", 1);
    necrosis_rt_check_live();
    printf("memory: %zu checks\n", count);
    return 0;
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

/* Inlined, so that no call is timed that is not the runtime's. */
static inline __attribute__((always_inline)) void row(const char *name, int64_t turns, void (*work)(void)) {
    double best = 1e18;
    for (int round = 0; round < 7; round++) {
        double start = now();
        for (int64_t i = 0; i < turns; i++) {
            work();
        }
        double each = (now() - start) / (double)turns;
        best = each < best ? each : best;
    }
    printf("%-32s %8.2f ns\n", name, best);
}

static int speed(void) {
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
    return 0;
}

int main(int count, char **values) {
    if (count == 2 && !strcmp(values[1], "check")) {
        return check();
    }
    if (count == 2 && !strcmp(values[1], "speed")) {
        return speed();
    }
    fputs("usage: native-memory-rites check|speed\n", stderr);
    return 2;
}
