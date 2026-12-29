/// One weighed specimen.
expose tissue Record {
    organ: str,
    grams: int,
}

/// Reads a line such as `liver, 1500`.
expose rite parse(line: str) -> Result[Record, str] {
    vessel parts = line.split(",");
    if parts.len() != 2 {
        return Err("expected `organ, grams` in: " ++ line);
    }
    return match parts[1].trim().parse() {
        Some(grams) => Ok(Record { organ: parts[0].trim(), grams: grams }),
        None => Err("the weight is not a number in: " ++ line),
    };
}

culture reads_a_line {
    match parse("rib, 30") {
        Ok(record) => {
            assert_eq(record.organ, "rib");
            assert_eq(record.grams, 30);
        },
        Err(message) => panic(message),
    }
}

culture refuses_a_word_as_weight {
    match parse("rib, heavy") {
        Ok(_) => panic("accepted a word"),
        Err(message) => assert_eq(message, "the weight is not a number in: rib, heavy"),
    }
}
