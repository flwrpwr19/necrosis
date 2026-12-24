#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* C has no map, so this is the usual one: open addressing in a table that is at most half full. */
typedef struct { char *key; size_t length; uint64_t hash; int64_t value; } Entry;
typedef struct { Entry *entries; size_t capacity, length; } Map;

static uint64_t hash_of(const char *text, size_t length) {
    uint64_t hash = UINT64_C(14695981039346656037);
    for (size_t i = 0; i < length; i++) hash = (hash ^ (unsigned char)text[i]) * UINT64_C(1099511628211);
    return hash;
}

static Entry *find(const Map *map, const char *key, size_t length, uint64_t hash) {
    size_t place = (size_t)hash & (map->capacity - 1);
    for (Entry *entry; (entry = &map->entries[place])->key; place = (place + 1) & (map->capacity - 1))
        if (entry->hash == hash && entry->length == length && !memcmp(entry->key, key, length)) return entry;
    return &map->entries[place];
}

static void grow(Map *map) {
    Map larger = {.capacity = map->capacity ? map->capacity * 2 : 16, .length = map->length};
    larger.entries = calloc(larger.capacity, sizeof(Entry));
    if (!larger.entries) exit(1);
    for (size_t i = 0; i < map->capacity; i++) {
        Entry *old = &map->entries[i];
        if (old->key) *find(&larger, old->key, old->length, old->hash) = *old;
    }
    free(map->entries);
    *map = larger;
}

static int64_t get(const Map *map, const char *key, size_t length) {
    return map->capacity ? find(map, key, length, hash_of(key, length))->value : 0;
}

/* The value of a key, which starts at 0. The map keeps its own copy of a new key. */
static int64_t *value_of(Map *map, const char *key, size_t length) {
    if (map->length * 2 >= map->capacity) grow(map);
    uint64_t hash = hash_of(key, length);
    Entry *entry = find(map, key, length, hash);
    if (!entry->key) {
        char *copy = malloc(length + 1);
        if (!copy) exit(1);
        memcpy(copy, key, length);
        copy[length] = 0;
        *entry = (Entry){copy, length, hash, 0};
        map->length++;
    }
    return &entry->value;
}

typedef struct { const char *start; size_t length; } Word;

int main(void) {
    size_t length = 0;
    char *text = malloc(2000 * 16), key[32];
    if (!text) return 1;
    for (int i = 0; i < 2000; i++) length += (size_t)sprintf(text + length, "word%d ", i * 7919 % 1009);
    Map counts = {0};
    for (int round = 0; round < 500; round++) {
        Word *words = NULL;
        size_t count = 0, capacity = 0;
        for (const char *start = text;;) {
            const char *end = memchr(start, ' ', (size_t)(text + length - start));
            if (count == capacity) {
                capacity = capacity ? capacity * 2 : 4;
                words = realloc(words, capacity * sizeof *words);
                if (!words) return 1;
            }
            words[count++] = (Word){start, (size_t)((end ? end : text + length) - start)};
            if (!end) break;
            start = end + 1;
        }
        for (size_t i = 0; i + 1 < count; i++) ++*value_of(&counts, words[i].start, words[i].length);
        free(words);
    }
    int64_t sum = 0;
    for (int i = 0; i < 1009; i++) {
        int64_t value = get(&counts, key, (size_t)sprintf(key, "word%d", i));
        if (value) sum = (sum * 31 + value) % 1000003;
    }
    printf("%zu\n%lld\n", counts.length, (long long)sum);
    for (size_t i = 0; i < counts.capacity; i++) free(counts.entries[i].key);
    free(counts.entries);
    free(text);
}
