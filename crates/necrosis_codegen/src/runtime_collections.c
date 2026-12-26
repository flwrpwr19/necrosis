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
