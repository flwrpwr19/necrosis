//! Decides which options of a rite are kept in two slots, not in an object.

use necrosis_ir::{
    definition, Callee, Function, InstructionKind, Intrinsic, LocalId, Scalar, TempId, Terminator,
    Value, VectorOperation,
};

use crate::abi::{scalar, slot_tissue};
use crate::counting::inputs;

/// Where an option is while the rite works on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    /// A handle to a counted object.
    Object,
    /// Whether there is a value, and the bits of the value.
    Pair,
}

pub(crate) struct Placement {
    temporaries: Vec<Place>,
    locals: Vec<Place>,
}

impl Placement {
    pub(crate) fn objects(function: &Function) -> Self {
        Self {
            temporaries: vec![Place::Object; function.temporaries.len()],
            locals: vec![Place::Object; function.locals.len()],
        }
    }

    /// Options that a load or a store connects are in the same place. They are
    /// pairs if each of them is `None` or a number from this rite, and the
    /// rite only looks into them.
    pub(crate) fn new(function: &Function) -> Self {
        let mut groups = Groups::new(function);
        for instruction in function.blocks.iter().flat_map(|block| &block.instructions) {
            groups.read(&instruction.kind);
        }
        for block in &function.blocks {
            if let Terminator::Return(Some(Value::Temp(id))) = block.terminator {
                groups.refuse(groups.temporary(id));
            }
        }
        let places = groups.places();
        let (locals, temporaries) = places.split_at(function.locals.len());
        Self {
            temporaries: temporaries.into(),
            locals: locals.into(),
        }
    }

    pub(crate) fn temporary(&self, id: TempId) -> Place {
        self.temporaries[id.0]
    }

    pub(crate) fn local(&self, id: LocalId) -> Place {
        self.locals[id.0]
    }
}

/// Sets of connected locals and temporaries. The locals come first.
struct Groups<'a> {
    function: &'a Function,
    /// The way to the first member of each set.
    parents: Vec<usize>,
    refused: Vec<bool>,
}

impl<'a> Groups<'a> {
    fn new(function: &'a Function) -> Self {
        let tissues = function.locals.iter().chain(&function.temporaries);
        let refused: Vec<_> = tissues
            .enumerate()
            .map(|(index, &tissue)| tissue != Scalar::Option || index < function.parameters)
            .collect();
        Self {
            function,
            parents: (0..refused.len()).collect(),
            refused,
        }
    }

    fn temporary(&self, id: TempId) -> usize {
        self.function.locals.len() + id.0
    }

    fn first(&self, mut member: usize) -> usize {
        while self.parents[member] != member {
            member = self.parents[member];
        }
        member
    }

    fn refuse(&mut self, member: usize) {
        self.refused[member] = true;
    }

    fn connect(&mut self, local: LocalId, id: TempId) {
        let (one, other) = (self.first(local.0), self.first(self.temporary(id)));
        self.parents[one.max(other)] = one.min(other);
    }

    fn read(&mut self, instruction: &InstructionKind) {
        match instruction {
            InstructionKind::Load { out, local } => return self.connect(*local, *out),
            InstructionKind::Store { local, value } => {
                if let Value::Temp(id) = value {
                    self.connect(*local, *id);
                }
                return;
            }
            InstructionKind::BorrowLocal { local, .. } => self.refuse(local.0),
            _ => {}
        }
        if let Some(out) = definition(instruction) {
            if !gives_number(self.function, instruction) {
                self.refuse(self.temporary(out));
            }
        }
        if !looks_into_number(self.function, instruction) {
            for id in inputs(instruction) {
                self.refuse(self.temporary(id));
            }
        }
    }

    fn places(&self) -> Vec<Place> {
        let mut refused = vec![false; self.parents.len()];
        for member in 0..self.parents.len() {
            refused[self.first(member)] |= self.refused[member];
        }
        (0..self.parents.len())
            .map(|member| {
                if refused[self.first(member)] {
                    Place::Object
                } else {
                    Place::Pair
                }
            })
            .collect()
    }
}

fn is_number(tissue: Scalar) -> bool {
    matches!(
        tissue,
        Scalar::Int | Scalar::Float | Scalar::Char | Scalar::Bool
    )
}

/// Whether the result is an option without a value or with a number.
fn gives_number(function: &Function, instruction: &InstructionKind) -> bool {
    let element = |tissue: Scalar| {
        tissue
            .vector_element()
            .or_else(|| tissue.queue_tissue())
            .or_else(|| tissue.map_tissues().map(|(_, value)| value))
    };
    let tissue = match instruction {
        InstructionKind::Call {
            callee: Callee::Intrinsic(Intrinsic::OptionNone),
            ..
        } => return true,
        InstructionKind::Call {
            callee: Callee::Intrinsic(Intrinsic::OptionSome),
            args,
            ..
        } => Some(scalar(function, args[0])),
        InstructionKind::Call {
            callee:
                Callee::Intrinsic(
                    Intrinsic::VecGet
                    | Intrinsic::VecPop
                    | Intrinsic::TypedVecGet
                    | Intrinsic::TypedVecPop
                    | Intrinsic::MapGet
                    | Intrinsic::QueuePop
                    | Intrinsic::QueuePeek,
                ),
            args,
            ..
        } => element(scalar(function, args[0])),
        InstructionKind::OwnedVector {
            place,
            op: VectorOperation::Get | VectorOperation::Pop,
            ..
        }
        | InstructionKind::OwnedCollection {
            place,
            op: Intrinsic::MapGet | Intrinsic::QueuePop | Intrinsic::QueuePeek,
            ..
        } => slot_tissue(function, *place)
            .owned_value()
            .and_then(element),
        _ => None,
    };
    tissue.is_some_and(is_number)
}

/// Whether the instruction asks an option if it has a value, or for its number.
fn looks_into_number(function: &Function, instruction: &InstructionKind) -> bool {
    match instruction {
        InstructionKind::Call {
            callee: Callee::Intrinsic(Intrinsic::OptionIsSome | Intrinsic::OptionInt),
            ..
        } => true,
        InstructionKind::Call {
            callee: Callee::Intrinsic(Intrinsic::OptionPayload),
            out: Some(out),
            ..
        } => is_number(function.temporaries[out.0]),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::Place::{Object, Pair};
    use super::*;
    use necrosis_ir::Program;

    /// The places of the options among the locals, then among the temporaries.
    fn places(rite: &str) -> Vec<Place> {
        let program: Program = format!("mir 1\n{rite}end\n").parse().unwrap();
        let function = &program.functions[0];
        let placement = Placement::new(function);
        let option = Scalar::Option;
        let locals = (0..function.locals.len())
            .filter(|&id| function.locals[id] == option)
            .map(|id| placement.local(LocalId(id)));
        let temporaries = (0..function.temporaries.len())
            .filter(|&id| function.temporaries[id] == option)
            .map(|id| placement.temporary(TempId(id)));
        locals.chain(temporaries).collect()
    }

    fn matched(map: &str, key: &str, value: &str) -> Vec<Place> {
        places(&format!(
            "rite 0 2 void 0:0:1
name main
locals {map} {key}
temps {map} {key} option bool {value}
block
  at 0:0:1 load 0 0
  at 0:0:1 load 1 1
  at 0:0:1 call 2 map_get %0 %1
  at 0:0:1 call 3 option_is_some %2
  branch %3 1 2
block
  at 0:0:1 call 4 option_payload %2
  jump 2
block
  return
"
        ))
    }

    /// A local that holds `None` or a number, and one more use of it.
    fn chosen(kind: &str, temporaries: &str, used: &str) -> Vec<Place> {
        places(&format!(
            "rite 0 1 {kind} 0:0:1
name main
locals bool option
temps bool option option option bool {temporaries}
block
  at 0:0:1 load 0 0
  at 0:0:1 call 1 option_none
  at 0:0:1 store 1 %1
  branch %0 1 2
block
  at 0:0:1 call 2 option_some 7
  at 0:0:1 store 1 %2
  jump 2
block
  at 0:0:1 load 3 1
  at 0:0:1 call 4 option_is_some %3
{used}"
        ))
    }

    #[test]
    fn an_option_of_a_number_in_a_collection_is_a_pair() {
        assert_eq!(matched("map:int:int", "int", "int"), [Pair]);
        assert_eq!(matched("map:str:float", "str", "float"), [Pair]);
        assert_eq!(matched("map:str:str", "str", "str"), [Object]);
        assert_eq!(matched("map:int:record", "int", "record"), [Object]);
    }

    #[test]
    fn an_owned_collection_of_numbers_gives_pairs() {
        let places = places(
            "rite 0 0 void 0:0:1
name main
locals owned:queue owned:queue:str
temps option option option owned:queue owned:queue:str
block
  at 0:0:1 call 3 own_collection
  at 0:0:1 store 0 %3
  at 0:0:1 call 4 own_collection
  at 0:0:1 store 1 %4
  at 0:0:1 owned_collection 0 0 queue_pop
  at 0:0:1 owned_collection 1 0 queue_peek
  at 0:0:1 owned_collection 2 1 queue_pop
  at 0:0:1 drop_owned 0
  at 0:0:1 drop_owned 1
  return
",
        );
        assert_eq!(places, [Pair, Pair, Object]);
    }

    #[test]
    fn a_local_with_none_or_a_number_is_a_pair() {
        assert_eq!(chosen("void", "", "  return\n"), [Pair; 4]);
    }

    #[test]
    fn an_option_that_leaves_the_rite_is_an_object() {
        let taken = "  at 0:0:1 call _ @1 %3
  return
end
rite 1 1 void 0:0:1
name take
locals option
temps
block
  return
";
        let wrapped = "  at 0:0:1 call 5 option_some %3\n  return\n";
        let held = "  at 0:0:1 call 5 record_new 1
  at 0:0:1 call _ record_set %5 0 %3
  return
";
        for (kind, temporaries, used) in [
            ("option", "", "  return %3\n"),
            ("void", "", taken),
            ("void", "option", wrapped),
            ("void", "record", held),
        ] {
            let places = chosen(kind, temporaries, used);
            assert_eq!(places[..4], [Object; 4], "{used}");
        }
    }

    #[test]
    fn an_option_that_may_come_from_a_caller_is_an_object() {
        let places = places(
            "rite 0 2 void 0:0:1
name main
locals bool option option
temps bool option option option
block
  at 0:0:1 load 0 0
  at 0:0:1 call 1 option_none
  at 0:0:1 store 2 %1
  branch %0 1 2
block
  at 0:0:1 load 2 1
  at 0:0:1 store 2 %2
  jump 2
block
  at 0:0:1 load 3 2
  return
",
        );
        assert_eq!(places, [Object; 5]);
    }
}
