use std::fmt::Write as _;
use std::hint::black_box;
use std::time::{Duration, Instant};

use necrosis_diags::FileId;
use necrosis_resolve::{query::Database, Module};

fn main() {
    const TOMES: usize = 10;
    const RITES_PER_TOME: usize = 250;
    let mut inputs = Vec::new();
    let mut modules = Vec::new();
    for index in 0..TOMES {
        let file = FileId(u32::try_from(index).unwrap());
        let mut source = String::new();
        for rite in 0..RITES_PER_TOME {
            writeln!(
                source,
                "rite f{rite}(start: int) -> int {{\n    vessel value = start + 1;\n    return value;\n}}"
            ).unwrap();
        }
        modules.push(Module::new(file, [format!("tome_{index}")]));
        inputs.push(source);
    }
    assert_eq!(
        inputs
            .iter()
            .map(|source| source.lines().count())
            .sum::<usize>(),
        10_000
    );

    let mut samples = Vec::new();
    for _ in 0..9 {
        let start = Instant::now();
        let mut database = Database::default();
        for (module, source) in modules.iter().zip(&inputs) {
            database.set_source(module.file, black_box(source));
        }
        let report = black_box(necrosis_check::check(&mut database, black_box(&modules)));
        samples.push(start.elapsed());
        assert!(report.lesions.is_empty(), "{:?}", report.lesions);
        assert!(report.deferred_types.is_empty() && report.deferred_ownership.is_empty());
    }
    samples.sort_unstable();
    let median = samples[samples.len() / 2];
    let budget = Duration::from_millis(200);
    println!(
        "Cold check, 10,000 lines: median {:.2?}, range {:.2?}–{:.2?}, budget {:.0?}",
        median,
        samples[0],
        samples[samples.len() - 1],
        budget
    );
}
