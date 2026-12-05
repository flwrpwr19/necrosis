/* Included after the region allocator, Vector, and String definitions. */

typedef struct {
    int64_t tag;
    uint64_t bits;
} Option;

static const Option none = {0};

void *necrosis_rt_own_option(const Option *source) {
    return own_copy(source, sizeof(*source));
}

void *necrosis_rt_read_owned_option(const OwnerAllocation *owner) {
    return read_owner_copy(owner, sizeof(Option));
}

const void *necrosis_rt_option_wrap(int64_t tag, uint64_t bits) {
    Option *option = region_alloc(sizeof(Option));
    *option = (Option){.tag = tag, .bits = bits};
    return option;
}

static const void *some_int(int64_t value) {
    return necrosis_rt_option_wrap(PAYLOAD_INT, (uint64_t)value);
}

const void *necrosis_rt_option_none(void) {
    return &none;
}

const void *necrosis_rt_vec_get_tagged(const void *handle, int64_t index, int64_t tag) {
    const Vector *vector = handle;
    return vector_has_index(vector, index)
        ? necrosis_rt_option_wrap(tag, vector->values[index]) : &none;
}

const void *necrosis_rt_vec_pop_tagged(void *handle, int64_t tag) {
    Vector *vector = handle;
    if (!vector->length) {
        return &none;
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
    Region *region;
} Map;

void *necrosis_rt_map_new(int64_t key_tag) {
    Map *map = region_alloc(sizeof(Map));
    *map = (Map){.key_tag = key_tag, .region = &startup_region};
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
    map->entries = allocate_in_region(map->region, bytes);
    memset(map->entries, 0, bytes);
    for (size_t i = 0; i < previous.capacity; i++) {
        MapEntry entry = previous.entries[i];
        if (entry.occupied) {
            *map_entry(map, entry.key) = entry;
        }
    }
}

static int64_t map_store(Map *map, uint64_t key, uint64_t value) {
    if (!map->capacity) {
        map_grow(map);
    }
    MapEntry *entry = map_entry(map, key);
    if (entry->occupied) {
        entry->value = value;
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
    return entry ? necrosis_rt_option_wrap(value_tag, entry->value) : &none;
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
    Region *region;
} Queue;

void *necrosis_rt_queue_new(void) {
    Queue *queue = region_alloc(sizeof(Queue));
    *queue = (Queue){.region = &startup_region};
    return queue;
}

static void queue_grow(Queue *queue) {
    if (queue->capacity > SIZE_MAX / sizeof(uint64_t) / 2) {
        necrosis_rt_lesion_exit("lesion: queue is too large");
    }
    size_t capacity = queue->capacity ? queue->capacity * 2 : 4;
    uint64_t *values = allocate_in_region(queue->region, capacity * sizeof(uint64_t));
    for (size_t i = 0; i < queue->length; i++) {
        values[i] = queue->values[(queue->head + i) % queue->capacity];
    }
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
        return &none;
    }
    uint64_t value = queue->values[queue->head];
    queue->head = (queue->head + 1) % queue->capacity;
    queue->length--;
    return necrosis_rt_option_wrap(tag, value);
}

const void *necrosis_rt_queue_peek_tagged(const void *handle, int64_t tag) {
    const Queue *queue = handle;
    return queue->length ? necrosis_rt_option_wrap(tag, queue->values[queue->head]) : &none;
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
        copy->entries = allocate_in_region(region, bytes);
        memcpy(copy->entries, source->entries, bytes);
    }
}

void *necrosis_rt_own_map(const Map *source) {
    OwnerAllocation *owner = new_owner(sizeof(Map));
    copy_map(owner->value, source, &owner->region);
    return owner;
}

void *necrosis_rt_new_owned_map(int64_t key_tag) {
    OwnerAllocation *owner = new_owner(sizeof(Map));
    *(Map *)owner->value = (Map){.key_tag = key_tag, .region = &owner->region};
    return owner;
}

void *necrosis_rt_read_owned_map(const OwnerAllocation *owner) {
    Map *copy = region_alloc(sizeof(Map));
    copy_map(copy, owner->value, &startup_region);
    return copy;
}

static void copy_queue(Queue *copy, const Queue *source, Region *region) {
    *copy = (Queue){.length = source->length, .capacity = source->capacity, .region = region};
    if (source->capacity) {
        copy->values = allocate_in_region(region, source->capacity * sizeof(*source->values));
        for (size_t i = 0; i < source->length; i++) {
            copy->values[i] = source->values[(source->head + i) % source->capacity];
        }
    }
}

void *necrosis_rt_own_queue(const Queue *source) {
    OwnerAllocation *owner = new_owner(sizeof(Queue));
    copy_queue(owner->value, source, &owner->region);
    return owner;
}

void *necrosis_rt_new_owned_queue(void) {
    OwnerAllocation *owner = new_owner(sizeof(Queue));
    *(Queue *)owner->value = (Queue){.region = &owner->region};
    return owner;
}

void *necrosis_rt_read_owned_queue(const OwnerAllocation *owner) {
    Queue *copy = region_alloc(sizeof(Queue));
    copy_queue(copy, owner->value, &startup_region);
    return copy;
}
