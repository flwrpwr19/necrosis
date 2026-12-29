graft ledger;
graft record::Record;
graft std::collections::Vec;
graft std::env;
graft std::fmt;
graft std::io;

rite main() -> Result[void, str] {
    vessel args = env::args();
    if args.is_empty() {
        return Err("usage: specimens FILE");
    }

    vessel text = io::read_to_string(args[0])?;
    vessel mut records: Vec[Record] = Vec::new();
    ledger::read(text, &mut records)?;
    vessel totals = ledger::totals(&records);
    for total in &totals {
        io::println(fmt::format("{} x{}: {} g", total.organ, total.count, total.grams));
    }
    return Ok(());
}
