use std::iter::Enumerate;
use std::str::{FromStr, Lines, SplitAsciiWhitespace};

use necrosis_diags::{FileId, Span};
use necrosis_resolve::SymbolId;

use super::{TextError, BINARY, HEADER, INTRINSICS, UNARY, VECTORS};
use crate::{
    Block, BlockId, Callee, Function, Instruction, InstructionKind, LocalId, OwnerSlot, Program,
    Scalar, TempId, Terminator, Value,
};

impl FromStr for Program {
    type Err = TextError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let mut reader = Reader {
            lines: input.lines().enumerate(),
            last: 0,
        };
        let version = reader.next()?;
        if version.text.trim() != HEADER {
            return Err(version.error("expected MIR format version 1"));
        }
        let mut functions = Vec::new();
        while let Some(header) = reader.optional() {
            functions.push(reader.function(header)?);
        }
        let program = Self { functions };
        program.verify().map_err(TextError::Invalid)?;
        Ok(program)
    }
}

#[derive(Clone, Copy)]
struct Line<'a> {
    number: usize,
    text: &'a str,
}

impl<'a> Line<'a> {
    fn error(self, message: impl Into<String>) -> TextError {
        TextError::Syntax {
            line: self.number,
            message: message.into(),
        }
    }

    fn fields(self) -> Fields<'a> {
        Fields {
            line: self,
            words: self.text.split_ascii_whitespace(),
        }
    }
}

struct Reader<'a> {
    lines: Enumerate<Lines<'a>>,
    last: usize,
}

impl<'a> Reader<'a> {
    fn optional(&mut self) -> Option<Line<'a>> {
        for (index, text) in self.lines.by_ref() {
            self.last = index + 1;
            if !text.trim().is_empty() {
                return Some(Line {
                    number: self.last,
                    text,
                });
            }
        }
        None
    }

    fn next(&mut self) -> Result<Line<'a>, TextError> {
        self.optional().ok_or_else(|| TextError::Syntax {
            line: self.last + 1,
            message: "unexpected end of MIR text".into(),
        })
    }

    fn function(&mut self, header: Line<'a>) -> Result<Function, TextError> {
        let mut fields = header.fields();
        fields.expect("rite")?;
        let symbol = SymbolId(fields.number("rite symbol")?);
        let parameters = fields.number("parameter count")?;
        let return_type = match fields.word("return tissue")? {
            "void" => None,
            value => Some(scalar(value, header)?),
        };
        let span = fields.span()?;
        let c_export = match fields.words.next() {
            None => false,
            Some("c_export") => true,
            Some(_) => return Err(header.error("unknown rite linkage")),
        };
        fields.end()?;

        let name = function_name(self.next()?)?;
        let locals = self.types("locals")?;
        let temporaries = self.types("temps")?;
        let mut blocks = Vec::new();
        loop {
            let line = self.next()?;
            match line.text.trim() {
                "end" => break,
                "block" => blocks.push(self.block()?),
                _ => return Err(line.error("expected a block or end of rite")),
            }
        }
        Ok(Function {
            name,
            c_export,
            symbol,
            span,
            parameters,
            locals,
            temporaries,
            return_type,
            blocks,
        })
    }

    fn types(&mut self, keyword: &str) -> Result<Vec<Scalar>, TextError> {
        let line = self.next()?;
        let mut fields = line.fields();
        fields.expect(keyword)?;
        fields.words.map(|word| scalar(word, line)).collect()
    }

    fn block(&mut self) -> Result<Block, TextError> {
        let mut instructions = Vec::new();
        loop {
            let line = self.next()?;
            let mut fields = line.fields();
            let op = fields.word("instruction or terminator")?;
            if op == "at" {
                let span = fields.span()?;
                let kind = instruction(&mut fields)?;
                fields.end()?;
                instructions.push(Instruction { span, kind });
            } else {
                let terminator = terminator(op, &mut fields)?;
                fields.end()?;
                return Ok(Block {
                    instructions,
                    terminator,
                });
            }
        }
    }
}

struct Fields<'a> {
    line: Line<'a>,
    words: SplitAsciiWhitespace<'a>,
}

impl<'a> Fields<'a> {
    fn word(&mut self, label: &str) -> Result<&'a str, TextError> {
        self.words
            .next()
            .ok_or_else(|| self.line.error(format!("missing {label}")))
    }

    fn expect(&mut self, keyword: &str) -> Result<(), TextError> {
        if self.words.next() == Some(keyword) {
            Ok(())
        } else {
            Err(self.line.error(format!("expected `{keyword}`")))
        }
    }

    fn number<T: FromStr>(&mut self, label: &str) -> Result<T, TextError> {
        number(self.word(label)?, self.line, label)
    }

    fn value(&mut self) -> Result<Value, TextError> {
        value(self.word("operand")?, self.line)
    }

    fn owner(&mut self) -> Result<OwnerSlot, TextError> {
        let word = self.word("owner slot")?;
        if let Some(temp) = word.strip_prefix("*%") {
            let temp = number(temp, self.line, "temporary")?;
            return Ok(OwnerSlot::Through(TempId(temp)));
        }
        if let Some(temp) = word.strip_prefix('%') {
            return Ok(OwnerSlot::Temp(TempId(number(
                temp,
                self.line,
                "temporary",
            )?)));
        }
        Ok(OwnerSlot::Local(LocalId(number(word, self.line, "local")?)))
    }

    fn span(&mut self) -> Result<Span, TextError> {
        let word = self.word("source span")?;
        let Some((file, offsets)) = word.split_once(':') else {
            return Err(self.line.error("expected source span as file:start:end"));
        };
        let Some((start, end)) = offsets.split_once(':') else {
            return Err(self.line.error("expected source span as file:start:end"));
        };
        let file = FileId(number(file, self.line, "source file")?);
        let start = number(start, self.line, "span start")?;
        let end = number(end, self.line, "span end")?;
        if end < start {
            return Err(self.line.error("source span ends before it starts"));
        }
        Ok(Span { file, start, end })
    }

    fn end(&mut self) -> Result<(), TextError> {
        if let Some(extra) = self.words.next() {
            Err(self.line.error(format!("unexpected token `{extra}`")))
        } else {
            Ok(())
        }
    }
}

fn function_name(line: Line<'_>) -> Result<String, TextError> {
    let text = line
        .text
        .strip_prefix("name ")
        .ok_or_else(|| line.error("expected rite name"))?;
    let mut characters = text.chars();
    let mut name = String::new();
    while let Some(ch) = characters.next() {
        let ch = if ch == '\\' {
            match characters.next() {
                Some('\\') => '\\',
                Some('r') => '\r',
                Some('n') => '\n',
                _ => return Err(line.error("invalid escape in rite name")),
            }
        } else {
            ch
        };
        name.push(ch);
    }
    Ok(name)
}

fn number<T: FromStr>(word: &str, line: Line<'_>, label: &str) -> Result<T, TextError> {
    word.parse()
        .map_err(|_| line.error(format!("invalid {label} `{word}`")))
}

fn scalar(word: &str, line: Line<'_>) -> Result<Scalar, TextError> {
    if let Some(referent) = word.strip_prefix("mut_ref:") {
        return unreferenced_scalar(referent, line)?
            .mutable_reference()
            .filter(|reference| {
                matches!(
                    reference,
                    Scalar::MutCollectionRef(_) | Scalar::MutOwnedRef(_)
                )
            })
            .ok_or_else(|| line.error("unsupported mutable reference tissue"));
    }
    unreferenced_scalar(word, line)
}

fn unreferenced_scalar(word: &str, line: Line<'_>) -> Result<Scalar, TextError> {
    if let Some(payload) = word.strip_prefix("owned:") {
        return unowned_scalar(payload, line)?
            .owned()
            .filter(|owner| {
                matches!(
                    owner,
                    Scalar::OwnedMap(_) | Scalar::OwnedSet(_) | Scalar::OwnedQueue(_)
                )
            })
            .ok_or_else(|| line.error("unsupported owned collection tissue"));
    }
    unowned_scalar(word, line)
}

fn unowned_scalar(word: &str, line: Line<'_>) -> Result<Scalar, TextError> {
    if let Some(fields) = word.strip_prefix("map:") {
        let (key, value) = fields
            .split_once(':')
            .ok_or_else(|| line.error("map tissue requires a key and a value"))?;
        let key = crate::HashKey::from_tissue(simple_scalar(key, line)?)
            .ok_or_else(|| line.error("unsupported map key tissue"))?;
        let value = crate::MapValue::from_tissue(held_scalar(value, line)?)
            .ok_or_else(|| line.error("unsupported map value tissue"))?;
        return Ok(Scalar::TypedMap(key, value));
    }
    if let Some(key) = word.strip_prefix("set:") {
        let key = crate::HashKey::from_tissue(simple_scalar(key, line)?)
            .ok_or_else(|| line.error("unsupported set element tissue"))?;
        return Ok(Scalar::TypedSet(key));
    }
    if let Some(element) = word.strip_prefix("queue:") {
        return Scalar::queue(held_scalar(element, line)?)
            .ok_or_else(|| line.error("unsupported queue element tissue"));
    }
    simple_scalar(word, line)
}

/// What a collection holds, which can be any other collection.
fn held_scalar(word: &str, line: Line<'_>) -> Result<Scalar, TextError> {
    if word == "collection" {
        return Ok(Scalar::Collection);
    }
    simple_scalar(word, line)
}

fn simple_scalar(word: &str, line: Line<'_>) -> Result<Scalar, TextError> {
    match word {
        "float" => Ok(Scalar::Float),
        "mut_float_ref" => Ok(Scalar::MutFloatRef),
        "owned_float" => Ok(Scalar::OwnedFloat),
        "float_vec" => Ok(Scalar::Vector(crate::VectorElement::Float)),
        "owned_float_vec" => Ok(Scalar::OwnedTypedVec(crate::VectorElement::Float)),
        "char" => Ok(Scalar::Char),
        "mut_char_ref" => Ok(Scalar::MutCharRef),
        "owned_char" => Ok(Scalar::OwnedChar),
        "char_vec" => Ok(Scalar::Vector(crate::VectorElement::Char)),
        "owned_char_vec" => Ok(Scalar::OwnedTypedVec(crate::VectorElement::Char)),
        "int" => Ok(Scalar::Int),
        "bool" => Ok(Scalar::Bool),
        "mut_int_ref" => Ok(Scalar::MutIntRef),
        "mut_bool_ref" => Ok(Scalar::MutBoolRef),
        "mut_str_ref" => Ok(Scalar::MutStrRef),
        "mut_record_ref" => Ok(Scalar::MutRecordRef),
        "str" => Ok(Scalar::Str),
        "owned_str" => Ok(Scalar::OwnedStr),
        "owned_int" => Ok(Scalar::OwnedInt),
        "owned_bool" => Ok(Scalar::OwnedBool),
        "owned_record" => Ok(Scalar::OwnedRecord),
        "owned_option" => Ok(Scalar::OwnedOption),
        "owned_result" => Ok(Scalar::OwnedResult),
        "owned_vec" => Ok(Scalar::OwnedIntVec),
        "owned_str_vec" => Ok(Scalar::OwnedStrVec),
        "owned_bool_vec" => Ok(Scalar::OwnedTypedVec(crate::VectorElement::Bool)),
        "owned_record_vec" => Ok(Scalar::OwnedTypedVec(crate::VectorElement::Record)),
        "owned_option_vec" => Ok(Scalar::OwnedTypedVec(crate::VectorElement::Option)),
        "owned_result_vec" => Ok(Scalar::OwnedTypedVec(crate::VectorElement::Result)),
        "str_vec" => Ok(Scalar::StrVec),
        "bool_vec" => Ok(Scalar::Vector(crate::VectorElement::Bool)),
        "record_vec" => Ok(Scalar::Vector(crate::VectorElement::Record)),
        "option_vec" => Ok(Scalar::Vector(crate::VectorElement::Option)),
        "result_vec" => Ok(Scalar::Vector(crate::VectorElement::Result)),
        "collection_vec" => Ok(Scalar::Vector(crate::VectorElement::Collection)),
        "owned_collection_vec" => Ok(Scalar::OwnedTypedVec(crate::VectorElement::Collection)),
        "result" => Ok(Scalar::Result),
        "option" => Ok(Scalar::Option),
        "map" => Ok(Scalar::Map),
        "set" => Ok(Scalar::Set),
        "queue" => Ok(Scalar::Queue),
        "handle" => Ok(Scalar::Handle),
        "record" => Ok(Scalar::Record),
        "local_record" => Ok(Scalar::LocalRecord),
        _ => Err(line.error(format!("unknown scalar tissue `{word}`"))),
    }
}

fn value(word: &str, line: Line<'_>) -> Result<Value, TextError> {
    if let Some(temp) = word.strip_prefix('%') {
        return Ok(Value::Temp(TempId(number(temp, line, "temporary")?)));
    }
    if let Some(bits) = word.strip_prefix("f64:") {
        return u64::from_str_radix(bits, 16)
            .map(Value::Float)
            .map_err(|_| line.error("invalid float operand bits"));
    }
    if let Some(code) = word.strip_prefix("char:") {
        return u32::from_str_radix(code, 16)
            .ok()
            .and_then(char::from_u32)
            .map(Value::Char)
            .ok_or_else(|| line.error("invalid Unicode scalar operand"));
    }
    match word {
        "true" => Ok(Value::Bool(true)),
        "false" => Ok(Value::Bool(false)),
        _ => number(word, line, "integer operand").map(Value::Int),
    }
}

fn instruction(fields: &mut Fields<'_>) -> Result<InstructionKind, TextError> {
    let op = fields.word("instruction")?;
    match op {
        "string" => {
            let out = TempId(fields.number("output temporary")?);
            let token = fields.word("string bytes")?;
            let bytes = token
                .strip_prefix('-')
                .filter(|bytes| {
                    bytes.len() % 2 == 0 && bytes.bytes().all(|byte| byte.is_ascii_hexdigit())
                })
                .ok_or_else(|| fields.line.error("invalid string byte encoding"))?;
            let bytes = (0..bytes.len())
                .step_by(2)
                .map(|index| {
                    u8::from_str_radix(&bytes[index..index + 2], 16).expect("validated hex byte")
                })
                .collect();
            let value =
                String::from_utf8(bytes).map_err(|_| fields.line.error("string is not UTF-8"))?;
            Ok(InstructionKind::String { out, value })
        }
        "load" => Ok(InstructionKind::Load {
            out: TempId(fields.number("output temporary")?),
            local: LocalId(fields.number("local")?),
        }),
        "store" => Ok(InstructionKind::Store {
            local: LocalId(fields.number("local")?),
            value: fields.value()?,
        }),
        "borrow_local" => Ok(InstructionKind::BorrowLocal {
            out: TempId(fields.number("output temporary")?),
            local: LocalId(fields.number("local")?),
        }),
        "load_ref" => Ok(InstructionKind::LoadRef {
            out: TempId(fields.number("output temporary")?),
            reference: fields.value()?,
        }),
        "store_ref" => Ok(InstructionKind::StoreRef {
            reference: fields.value()?,
            value: fields.value()?,
        }),
        "take_owned" => Ok(InstructionKind::TakeOwned {
            out: TempId(fields.number("output temporary")?),
            local: LocalId(fields.number("local")?),
        }),
        "read_owned" => Ok(InstructionKind::ReadOwned {
            out: TempId(fields.number("output temporary")?),
            place: fields.owner()?,
        }),
        "drop_owned" => Ok(InstructionKind::DropOwned {
            place: fields.owner()?,
        }),
        "release" => Ok(InstructionKind::Release {
            local: LocalId(fields.number("local")?),
        }),
        "owned_collection" => owned_collection(fields),
        "owned_vec" => owned_vector(fields),
        "call" => call(fields),
        _ => {
            if let Some(&(_, op)) = BINARY.iter().find(|(name, _)| *name == op) {
                Ok(InstructionKind::Binary {
                    out: TempId(fields.number("output temporary")?),
                    op,
                    left: fields.value()?,
                    right: fields.value()?,
                })
            } else if let Some(&(_, op)) = UNARY.iter().find(|(name, _)| *name == op) {
                Ok(InstructionKind::Unary {
                    out: TempId(fields.number("output temporary")?),
                    op,
                    input: fields.value()?,
                })
            } else {
                Err(fields.line.error(format!("unknown instruction `{op}`")))
            }
        }
    }
}

fn owned_vector(fields: &mut Fields<'_>) -> Result<InstructionKind, TextError> {
    let out = match fields.word("output temporary or _")? {
        "_" => None,
        word => Some(TempId(number(word, fields.line, "output temporary")?)),
    };
    let place = fields.owner()?;
    let name = fields.word("owned vector operation")?;
    let &(_, op) = VECTORS
        .iter()
        .find(|(op, _)| *op == name)
        .ok_or_else(|| fields.line.error("unknown owned vector operation"))?;
    let args = match fields.word("operand or _")? {
        "_" => Vec::new(),
        word => std::iter::once(word)
            .chain(fields.words.by_ref())
            .map(|word| value(word, fields.line))
            .collect::<Result<_, _>>()?,
    };
    Ok(InstructionKind::OwnedVector {
        out,
        place,
        op,
        args,
    })
}

fn owned_collection(fields: &mut Fields<'_>) -> Result<InstructionKind, TextError> {
    let out = match fields.word("output temporary or _")? {
        "_" => None,
        word => Some(TempId(number(word, fields.line, "output temporary")?)),
    };
    let place = fields.owner()?;
    let name = fields.word("collection operation")?;
    let &(_, op) = INTRINSICS
        .iter()
        .find(|(op, _)| *op == name)
        .ok_or_else(|| fields.line.error("unknown owned collection operation"))?;
    let args = fields
        .words
        .by_ref()
        .map(|word| value(word, fields.line))
        .collect::<Result<_, _>>()?;
    Ok(InstructionKind::OwnedCollection {
        out,
        place,
        op,
        args,
    })
}

fn call(fields: &mut Fields<'_>) -> Result<InstructionKind, TextError> {
    let out = match fields.word("output temporary or _")? {
        "_" => None,
        word => Some(TempId(number(word, fields.line, "output temporary")?)),
    };
    let word = fields.word("callee")?;
    let callee = if let Some(symbol) = word.strip_prefix('@') {
        Callee::Rite(SymbolId(number(symbol, fields.line, "rite symbol")?))
    } else if let Some(&(_, intrinsic)) = INTRINSICS.iter().find(|(name, _)| *name == word) {
        Callee::Intrinsic(intrinsic)
    } else {
        return Err(fields.line.error(format!("unknown callee `{word}`")));
    };
    let args = fields
        .words
        .by_ref()
        .map(|word| value(word, fields.line))
        .collect::<Result<_, _>>()?;
    Ok(InstructionKind::Call { out, callee, args })
}

fn terminator(op: &str, fields: &mut Fields<'_>) -> Result<Terminator, TextError> {
    match op {
        "extern" => Ok(Terminator::Extern),
        "panic" => Ok(Terminator::Panic(fields.value()?)),
        "jump" => Ok(Terminator::Jump(BlockId(fields.number("block target")?))),
        "branch" => Ok(Terminator::Branch {
            condition: fields.value()?,
            yes: BlockId(fields.number("true target")?),
            no: BlockId(fields.number("false target")?),
        }),
        "switch" => {
            let input = fields.value()?;
            let otherwise = BlockId(fields.number("default target")?);
            let mut cases = Vec::new();
            while let Some(key) = fields.words.next() {
                let key = number(key, fields.line, "case value")?;
                let target = BlockId(fields.number("case target")?);
                cases.push((key, target));
            }
            Ok(Terminator::Switch {
                input,
                cases,
                otherwise,
            })
        }
        "return" => Ok(Terminator::Return(
            fields
                .words
                .next()
                .map(|word| value(word, fields.line))
                .transpose()?,
        )),
        _ => Err(fields.line.error(format!("unknown terminator `{op}`"))),
    }
}
