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
