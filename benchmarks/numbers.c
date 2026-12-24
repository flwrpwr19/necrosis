#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

/* C has no map, so this is the usual one: open addressing in a table that is at most half full. */
typedef struct { int64_t key, value; } Entry; /* a value of 0 marks an empty entry */
typedef struct { Entry *entries; size_t capacity, length; } Map;

static Entry *find(const Map *map, int64_t key) {
    uint64_t hash = (uint64_t)key * UINT64_C(0x9e3779b97f4a7c15);
    size_t place = (size_t)(hash ^ hash >> 32) & (map->capacity - 1);
    while (map->entries[place].value && map->entries[place].key != key) place = (place + 1) & (map->capacity - 1);
    return &map->entries[place];
}

static void grow(Map *map) {
    Map larger = {.capacity = map->capacity ? map->capacity * 2 : 16, .length = map->length};
    larger.entries = calloc(larger.capacity, sizeof(Entry));
    if (!larger.entries) exit(1);
    for (size_t i = 0; i < map->capacity; i++)
        if (map->entries[i].value) *find(&larger, map->entries[i].key) = map->entries[i];
    free(map->entries);
    *map = larger;
}

static int64_t get(const Map *map, int64_t key) { return map->capacity ? find(map, key)->value : 0; }

static void insert(Map *map, int64_t key, int64_t value) {
    if (map->length * 2 >= map->capacity) grow(map);
    Entry *entry = find(map, key);
    map->length += !entry->value;
    *entry = (Entry){key, value};
}

int main(void) {
    Map counts = {0};
    for (int64_t i = 0; i < 10000000; i++) {
        int64_t key = i * 7919 % 100003;
        insert(&counts, key, get(&counts, key) + 1);
    }
    int64_t sum = 0;
    for (int64_t key = 0; key < 200000; key++) {
        int64_t value = get(&counts, key);
        if (value) sum = (sum * 31 + value) % 1000003;
    }
    printf("%zu\n%lld\n", counts.length, (long long)sum);
    free(counts.entries);
}
