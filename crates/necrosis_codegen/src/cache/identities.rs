use std::collections::{hash_map::DefaultHasher, HashMap, HashSet};
use std::hash::{Hash, Hasher};

use necrosis_diags::{FileId, SourceMap, Span};
use necrosis_ir::{Callee, InstructionKind, Program};
use necrosis_resolve::SymbolId;

/// Keep object names and relocations independent of the resolver's traversal order.
pub(crate) fn canonicalize(
    program: &Program,
    entry: SymbolId,
    sources: &SourceMap,
) -> (Program, SymbolId) {
    let mut files = HashMap::new();
    let mut symbols = HashMap::new();
    let mut occurrences = HashMap::new();
    let mut used_files = HashSet::new();
    let mut used_symbols = HashSet::new();
    for function in &program.functions {
        let file = function.span.file;
        let name = sources.name(file);
        files.entry(file.0).or_insert_with(|| {
            let candidate = hash(name);
            let bytes = candidate.to_le_bytes();
            let mut id = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            while !used_files.insert(id) {
                id = id.wrapping_add(1);
            }
            FileId(id)
        });
        // Multiple specializations can share one qualified rite name.
        let ordinal = occurrences
            .entry((file.0, &function.name))
            .or_insert(0_usize);
        let mut id = usize::try_from(hash(&(name, &function.name, *ordinal)))
            .expect("native code generation uses a 64-bit host");
        *ordinal += 1;
        while !used_symbols.insert(id) {
            id = id.wrapping_add(1);
        }
        symbols.insert(function.symbol.0, SymbolId(id));
    }
    let mut canonical = program.clone();
    for function in &mut canonical.functions {
        function.symbol = symbols[&function.symbol.0];
        let file = files[&function.span.file.0];
        let origin = Span {
            file,
            start: 0,
            end: 0,
        };
        function.span = origin;
        for instruction in function
            .blocks
            .iter_mut()
            .flat_map(|block| &mut block.instructions)
        {
            instruction.span = origin;
            if let InstructionKind::Call {
                callee: Callee::Rite(target),
                ..
            } = &mut instruction.kind
            {
                *target = symbols[&target.0];
            }
        }
    }
    (canonical, symbols[&entry.0])
}

fn hash(value: &(impl Hash + ?Sized)) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}
