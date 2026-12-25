//! Decides which options and records of a rite are kept in slots, not in an object.

use std::collections::BTreeMap;

use crate::{
    definition, Callee, Function, InstructionKind, Intrinsic, LocalId, Scalar, TempId, Terminator,
    Value, VectorOperation,
};

use crate::verify::{inputs, scalar, slot_tissue};

/// The most fields of a record that is kept in slots.
const FIELDS: i64 = 8;

/// Where an option or a record is while the rite works on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// A handle to a counted object.
    Object,
    /// Whether there is a value, and the bits of the value.
    Pair,
    /// Whether there is a record, and the bits of each of its fields.
    Fields(usize),
}

impl Place {
    /// The slots next to the one that tells whether there is a value.
    #[must_use]
    pub fn parts(self) -> Option<usize> {
        match self {
            Self::Object => None,
            Self::Pair => Some(1),
            Self::Fields(count) => Some(count),
        }
    }
}

/// The place of each option and record of a rite.
pub struct Placement {
    temporaries: Vec<Place>,
    locals: Vec<Place>,
}

impl Placement {
    /// Every option and record in an object.
    #[must_use]
    pub fn objects(function: &Function) -> Self {
        Self {
            temporaries: vec![Place::Object; function.temporaries.len()],
            locals: vec![Place::Object; function.locals.len()],
        }
    }

    /// Options and records that a load, a store or a wrapping connects are in
    /// the same place. Options are pairs if each of them is `None` or a number
    /// from this rite, and the rite only looks into them. The same goes for
    /// records of numbers, which are never changed once they are built, so
    /// that a copy of the fields is as good as the record.
    #[must_use]
    pub fn new(function: &Function) -> Self {
        let mut groups = Groups::new(function);
        for block in &function.blocks {
            for instruction in &block.instructions {
                groups.read(&instruction.kind);
            }
            groups.finish_records();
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

    #[must_use]
    pub fn temporary(&self, id: TempId) -> Place {
        self.temporaries[id.0]
    }

    #[must_use]
    pub fn local(&self, id: LocalId) -> Place {
        self.locals[id.0]
    }
}

/// What the options and records in a set are made of.
#[derive(Clone, PartialEq, Eq)]
enum Shape {
    Number,
    Record(Vec<Scalar>),
}

/// What the rite reads from an option or a record.
#[derive(Clone)]
enum Read {
    Found,
    Number,
    Field(Value, Scalar),
}

/// Sets of connected locals and temporaries. The locals come first.
struct Groups<'a> {
    function: &'a Function,
    /// The way to the first member of each set.
    parents: Vec<usize>,
    refused: Vec<bool>,
    shapes: Vec<(usize, Shape)>,
    reads: Vec<(usize, Read)>,
    /// Records of this block that so far only got fields.
    unfinished: BTreeMap<usize, Vec<Option<Scalar>>>,
}

impl<'a> Groups<'a> {
    fn new(function: &'a Function) -> Self {
        let tissues = function.locals.iter().chain(&function.temporaries);
        let refused: Vec<_> = tissues
            .enumerate()
            .map(|(index, tissue)| {
                !matches!(tissue, Scalar::Option | Scalar::Record) || index < function.parameters
            })
            .collect();
        Self {
            function,
            parents: (0..refused.len()).collect(),
            refused,
            shapes: Vec::new(),
            reads: Vec::new(),
            unfinished: BTreeMap::new(),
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

    fn connect(&mut self, one: usize, other: usize) {
        let (one, other) = (self.first(one), self.first(other));
        self.parents[one.max(other)] = one.min(other);
    }

    fn read(&mut self, instruction: &InstructionKind) {
        if self.set_field(instruction) {
            return;
        }
        for id in inputs(instruction) {
            self.finish_record(self.temporary(id));
        }
        match instruction {
            InstructionKind::Load { out, local } => {
                return self.connect(local.0, self.temporary(*out));
            }
            InstructionKind::Store { local, value } => {
                if let Value::Temp(id) = value {
                    self.connect(local.0, self.temporary(*id));
                }
                return;
            }
            InstructionKind::BorrowLocal { local, .. } => self.refuse(local.0),
            _ => {}
        }
        if self.wraps_record(instruction) {
            return;
        }
        if let Some(out) = definition(instruction) {
            let member = self.temporary(out);
            match given(self.function, instruction) {
                Given::Number => self.shapes.push((member, Shape::Number)),
                Given::Record(count) => {
                    self.unfinished.insert(member, vec![None; count]);
                }
                Given::Nothing => {}
                Given::Other => self.refuse(member),
            }
        }
        let read = reads(self.function, instruction);
        for id in inputs(instruction) {
            let member = self.temporary(id);
            match read {
                Some(ref read) => self.reads.push((member, read.clone())),
                None => self.refuse(member),
            }
        }
    }

    /// Whether the instruction gives a new record its next field.
    fn set_field(&mut self, instruction: &InstructionKind) -> bool {
        let InstructionKind::Call {
            callee: Callee::Intrinsic(Intrinsic::RecordSet),
            args,
            ..
        } = instruction
        else {
            return false;
        };
        let (Value::Temp(id), Value::Int(index)) = (args[0], args[1]) else {
            return false;
        };
        let tissue = scalar(self.function, args[2]);
        let member = self.temporary(id);
        let field = usize::try_from(index)
            .ok()
            .and_then(|index| self.unfinished.get_mut(&member)?.get_mut(index));
        match field {
            Some(field) if field.is_none() && is_number(tissue) => {
                *field = Some(tissue);
                true
            }
            _ => false,
        }
    }

    /// A record without a value in each field cannot be in slots.
    fn finish_record(&mut self, member: usize) {
        if let Some(fields) = self.unfinished.remove(&member) {
            match fields.into_iter().collect() {
                Some(fields) => self.shapes.push((member, Shape::Record(fields))),
                None => self.refuse(member),
            }
        }
    }

    fn finish_records(&mut self) {
        while let Some((&member, _)) = self.unfinished.first_key_value() {
            self.finish_record(member);
        }
    }

    /// Whether the instruction puts a record into an option, or takes it out.
    fn wraps_record(&mut self, instruction: &InstructionKind) -> bool {
        let InstructionKind::Call {
            out: Some(out),
            callee: Callee::Intrinsic(intrinsic),
            args,
        } = instruction
        else {
            return false;
        };
        let record = match intrinsic {
            Intrinsic::OptionSome => scalar(self.function, args[0]),
            Intrinsic::OptionPayload => self.function.temporaries[out.0],
            _ => return false,
        };
        let Value::Temp(id) = args[0] else {
            return false;
        };
        if record == Scalar::Record {
            self.connect(self.temporary(id), self.temporary(*out));
        }
        record == Scalar::Record
    }

    fn places(&self) -> Vec<Place> {
        let count = self.parents.len();
        let mut refused = vec![false; count];
        for member in 0..count {
            refused[self.first(member)] |= self.refused[member];
        }
        let mut shapes: Vec<Option<&Shape>> = vec![None; count];
        for (member, shape) in &self.shapes {
            let first = self.first(*member);
            refused[first] |= *shapes[first].get_or_insert(shape) != shape;
        }
        for (member, read) in &self.reads {
            let first = self.first(*member);
            refused[first] |= !match (read, shapes[first]) {
                (Read::Found, _) | (Read::Number, None | Some(Shape::Number)) => true,
                (Read::Field(Value::Int(index), tissue), Some(Shape::Record(fields))) => {
                    usize::try_from(*index).is_ok_and(|index| fields.get(index) == Some(tissue))
                }
                _ => false,
            };
        }
        (0..count)
            .map(|member| {
                let first = self.first(member);
                if refused[first] {
                    Place::Object
                } else if let Some(Shape::Record(fields)) = shapes[first] {
                    Place::Fields(fields.len())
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

/// What the result of an instruction is.
enum Given {
    /// An option without a value.
    Nothing,
    /// An option that has a number, if it has a value.
    Number,
    /// A new record with this many fields.
    Record(usize),
    Other,
}

fn given(function: &Function, instruction: &InstructionKind) -> Given {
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
        } => return Given::Nothing,
        InstructionKind::Call {
            callee: Callee::Intrinsic(Intrinsic::RecordNew),
            args,
            ..
        } => {
            return match args.as_slice() {
                &[Value::Int(count @ 0..=FIELDS)] => {
                    Given::Record(usize::try_from(count).expect("a small count"))
                }
                _ => Given::Other,
            }
        }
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
    if tissue.is_some_and(is_number) {
        Given::Number
    } else {
        Given::Other
    }
}

/// What the instruction reads from its first argument, if it only looks into
/// it.
fn reads(function: &Function, instruction: &InstructionKind) -> Option<Read> {
    let InstructionKind::Call {
        callee: Callee::Intrinsic(intrinsic),
        args,
        out: Some(out),
    } = instruction
    else {
        return None;
    };
    let tissue = function.temporaries[out.0];
    match intrinsic {
        Intrinsic::OptionIsSome => Some(Read::Found),
        Intrinsic::OptionInt | Intrinsic::OptionPayload if is_number(tissue) => Some(Read::Number),
        Intrinsic::RecordGet if is_number(tissue) => Some(Read::Field(args[1], tissue)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::Place::{Fields, Object, Pair};
    use super::*;
    use crate::Program;

    /// The places of the options and records among the locals, then among the temporaries.
    fn places(rite: &str) -> Vec<Place> {
        let program: Program = format!("mir 1\n{rite}end\n").parse().unwrap();
        let function = &program.functions[0];
        let placement = Placement::new(function);
        let is_shown = |tissue| matches!(tissue, Scalar::Option | Scalar::Record);
        let locals = (0..function.locals.len())
            .filter(|&id| is_shown(function.locals[id]))
            .map(|id| placement.local(LocalId(id)));
        let temporaries = (0..function.temporaries.len())
            .filter(|&id| is_shown(function.temporaries[id]))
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
        assert_eq!(matched("map:int:record", "int", "record"), [Object; 2]);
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
    /// What an inlined `make` leaves: a local with `None` or a record of an
    /// integer and a `kind`, of which the rite reads the second field.
    fn made(kind: &str, value: &str, temporaries: &str, used: &str) -> Vec<Place> {
        places(&format!(
            "rite 0 1 void 0:0:1
name main
locals bool option {kind}
temps bool option record option option bool record {kind} {kind}{temporaries}
block
  at 0:0:1 load 0 0
  at 0:0:1 call 1 option_none
  at 0:0:1 store 1 %1
  at 0:0:1 {value}
  at 0:0:1 store 2 %8
  branch %0 1 2
block
  at 0:0:1 call 2 record_new 2
  at 0:0:1 call _ record_set %2 0 7
  at 0:0:1 call _ record_set %2 1 %8
{used}  at 0:0:1 call 3 option_some %2
  at 0:0:1 store 1 %3
  jump 2
block
  at 0:0:1 load 4 1
  at 0:0:1 call 5 option_is_some %4
  branch %5 3 4
block
  at 0:0:1 call 6 option_payload %4
  at 0:0:1 call 7 record_get %6 1
  jump 4
block
  return
"
        ))
    }

    #[test]
    fn a_record_of_numbers_that_stays_in_the_rite_is_its_fields() {
        let float = "mul 8 f64:4000000000000000 f64:4000000000000000";
        assert_eq!(made("float", float, "", ""), [Fields(2); 6]);
    }

    #[test]
    fn a_record_with_a_text_or_one_that_leaves_the_rite_is_an_object() {
        let int = "mul 8 2 3";
        assert_eq!(made("int", int, "", ""), [Fields(2); 6]);
        assert_eq!(made("str", "call 8 display 1", "", ""), [Object; 6]);
        let pushed = "  at 0:0:1 call 9 typed_vec_new\n  at 0:0:1 call _ typed_vec_push %9 %2\n";
        assert_eq!(made("int", int, " record_vec", pushed), [Object; 6]);
        let taken = |kind: &str, ending: &str| {
            places(&format!(
                "rite 0 0 {kind} 0:0:1
name main
locals
temps record
block
  at 0:0:1 call 0 record_new 1
  at 0:0:1 call _ record_set %0 0 7
{ending}end
rite 1 1 void 0:0:1
name take
locals record
temps
block
  return
"
            ))
        };
        assert_eq!(taken("record", "  return %0\n"), [Object]);
        assert_eq!(
            taken("void", "  at 0:0:1 call _ @1 %0\n  return\n"),
            [Object]
        );
        assert_eq!(taken("void", "  return\n"), [Fields(1)]);
    }

    /// `previous = current; current = Point { .. }` copies the fields.
    #[test]
    fn a_record_that_outlives_a_turn_is_its_fields() {
        let places = places(
            "rite 0 0 void 0:0:1
name main
locals record record
temps record record record int
block
  at 0:0:1 call 0 record_new 1
  at 0:0:1 call _ record_set %0 0 7
  at 0:0:1 store 0 %0
  jump 1
block
  at 0:0:1 load 1 0
  at 0:0:1 store 1 %1
  at 0:0:1 call 2 record_new 1
  at 0:0:1 call _ record_set %2 0 8
  at 0:0:1 store 0 %2
  at 0:0:1 call 3 record_get %1 0
  jump 1
",
        );
        assert_eq!(places, [Fields(1); 5]);
    }

    #[test]
    fn a_record_that_is_changed_after_a_copy_or_has_no_known_field_is_an_object() {
        let built = |field: usize, lines: &[&str]| {
            let lines: Vec<_> = lines
                .iter()
                .map(|line| format!("  at 0:0:1 {line}\n"))
                .collect();
            places(&format!(
                "rite 0 0 void 0:0:1\nname main\nlocals record\ntemps record int\nblock\n{}  at 0:0:1 call 1 record_get %0 {field}\n  return\n",
                lines.concat()
            ))
        };
        let new = "call 0 record_new 1";
        let set = "call _ record_set %0 0 7";
        let kept = "store 0 %0";
        assert_eq!(built(0, &[new, set, kept]), [Fields(1); 2]);
        assert_eq!(built(0, &[new, kept, set]), [Object; 2]);
        assert_eq!(built(0, &[new, kept]), [Object; 2]);
        assert_eq!(built(0, &[new, set, set, kept]), [Object; 2]);
        assert_eq!(built(1, &[new, set, kept]), [Object; 2]);
        assert_eq!(built(0, &["call 0 record_new 9", kept]), [Object; 2]);
    }

    #[test]
    fn records_of_two_shapes_in_one_local_are_objects() {
        let places = places(
            "rite 0 0 void 0:0:1
name main
locals record
temps record record
block
  at 0:0:1 call 0 record_new 1
  at 0:0:1 call _ record_set %0 0 7
  at 0:0:1 store 0 %0
  at 0:0:1 call 1 record_new 1
  at 0:0:1 call _ record_set %1 0 true
  at 0:0:1 store 0 %1
  return
",
        );
        assert_eq!(places, [Object; 3]);
    }
}
