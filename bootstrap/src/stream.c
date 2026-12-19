#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <inttypes.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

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
    ssize_t length = getline(&line, &line_capacity, stdin);
    if (length < 0) {
        int64_t status = feof(stdin) && !ferror(stdin) ? 0 : -1;
        free(line);
        free(fields);
        line = NULL;
        fields = NULL;
        line_capacity = 0;
        field_capacity = 0;
        return status;
    }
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
    DROP_OWNED, UNARY_OR_SLOT, BINARY, OWNED_VEC, CALL, OWNED_COLLECTION, ONE
};

int64_t bootstrap_keyword(int64_t index) {
    static const struct { const char *word; enum keyword kind; } keywords[] = {
        {"at", AT}, {"return", RETURN}, {"load", UNARY_OR_SLOT}, {"store", UNARY_OR_SLOT},
        {"call", CALL}, {"block", BLOCK}, {"end", END}, {"rite", RITE},
        {"name", NAME}, {"locals", LOCALS}, {"temps", TEMPS}, {"mir", MIR}, {"1", ONE},
        {"extern", EXTERN}, {"panic", PANIC}, {"jump", JUMP}, {"branch", BRANCH},
        {"switch", SWITCH}, {"drop_owned", DROP_OWNED}, {"string", UNARY_OR_SLOT},
        {"borrow_local", UNARY_OR_SLOT}, {"load_ref", UNARY_OR_SLOT},
        {"store_ref", UNARY_OR_SLOT}, {"take_owned", UNARY_OR_SLOT},
        {"read_owned", UNARY_OR_SLOT}, {"neg", UNARY_OR_SLOT}, {"not", UNARY_OR_SLOT},
        {"add", BINARY}, {"sub", BINARY}, {"mul", BINARY}, {"div", BINARY},
        {"rem", BINARY}, {"eq", BINARY}, {"ne", BINARY}, {"lt", BINARY},
        {"le", BINARY}, {"gt", BINARY}, {"ge", BINARY},
        {"owned_vec", OWNED_VEC}, {"owned_collection", OWNED_COLLECTION}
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
