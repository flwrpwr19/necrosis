graft record;
graft record::Record;
graft std::collections::Map;
graft std::collections::Vec;

/// The total weight of one organ.
expose tissue Total {
    organ: str,
    count: int,
    grams: int,
}

/// Adds each line of a log to `records`. Skips blank lines and lines that start with `#`.
expose rite read(text: str, records: &mut Vec[Record]) -> Result[void, str] {
    vessel lines = text.split("\n");
    for line in &lines {
        vessel entry = line.trim();
        if entry.is_empty() || comment(entry) {
            continue;
        }
        records.push(record::parse(entry)?);
    }
    return Ok(());
}

rite comment(line: str) -> bool {
    return match line.slice(0, 1) {
        Some(first) => first == "#",
        None => false,
    };
}

/// Adds up the records of each organ, in the order of first appearance.
expose rite totals(records: &Vec[Record]) -> Vec[Total] {
    vessel mut found: Vec[Total] = Vec::new();
    vessel mut places: Map[str, int] = Map::new();
    for record in records {
        match places.get(record.organ) {
            Some(place) => {
                found[*place].count = found[*place].count + 1;
                found[*place].grams = found[*place].grams + record.grams;
            },
            None => {
                places.insert(record.organ, found.len());
                found.push(Total { organ: record.organ, count: 1, grams: record.grams });
            },
        }
    }
    return found;
}
