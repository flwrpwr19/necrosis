tissue Batch {
    samples: int,
}

rite double_count(batch: &Batch) -> int {
    return batch.samples * 2;
}

culture counted_twice {
    vessel batch = Batch { samples: 3 };
    assert_eq(double_count(&batch), 6);
    assert_eq(batch.samples, 3);
}
