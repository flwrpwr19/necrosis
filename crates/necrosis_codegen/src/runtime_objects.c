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
