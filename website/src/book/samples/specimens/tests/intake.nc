graft ledger;
graft record::Record;
graft std::collections::Vec;

culture groups_by_organ {
    vessel mut records: Vec[Record] = Vec::new();
    match ledger::read("# morning\nliver, 1500\nrib, 30\nliver, 1420\n", &mut records) {
        Ok(_) => {},
        Err(message) => panic(message),
    }

    vessel totals = ledger::totals(&records);
    assert_eq(totals.len(), 2);
    assert_eq(totals[0].organ, "liver");
    assert_eq(totals[0].count, 2);
    assert_eq(totals[0].grams, 2920);
}
