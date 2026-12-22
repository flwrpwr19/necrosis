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
