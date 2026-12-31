//! Type signatures for standard collection, string and number methods.

use super::methods::MethodReceiver;
use crate::Ty;

pub(super) fn method(receiver: &Ty, name: &str) -> Option<(MethodReceiver, Ty)> {
    use MethodReceiver::{Mutable, Shared};

    let (mode, params, result) = match (receiver, name) {
        (Ty::Vec(item) | Ty::Queue(item), "push") => (Mutable, vec![(**item).clone()], Ty::Void),
        (Ty::Vec(item) | Ty::Queue(item), "pop") => (Mutable, Vec::new(), Ty::Option(item.clone())),
        (Ty::Vec(item), "get") => (Shared, vec![Ty::Int], borrowed_item(item)),
        (Ty::Map(key, value), "insert") => {
            (Mutable, vec![(**key).clone(), (**value).clone()], Ty::Void)
        }
        (Ty::Map(key, value), "get") => (Shared, vec![(**key).clone()], borrowed_item(value)),
        (Ty::Set(item), "insert") => (Mutable, vec![(**item).clone()], Ty::Bool),
        (Ty::Set(item), "contains") => (Shared, vec![(**item).clone()], Ty::Bool),
        (Ty::Queue(item), "peek") => (Shared, Vec::new(), borrowed_item(item)),
        (Ty::Vec(_) | Ty::Map(..) | Ty::Set(_) | Ty::Queue(_) | Ty::Str, "len") => {
            (Shared, Vec::new(), Ty::Int)
        }
        (Ty::Vec(_) | Ty::Map(..) | Ty::Set(_) | Ty::Queue(_) | Ty::Str, "is_empty") => {
            (Shared, Vec::new(), Ty::Bool)
        }
        (Ty::Int, "to_float") => (Shared, Vec::new(), Ty::Float),
        (Ty::Float, "to_int") => (Shared, Vec::new(), Ty::Int),
        (Ty::Str, "uppercase" | "trim") => (Shared, Vec::new(), Ty::Str),
        (Ty::Str, "parse") => (Shared, Vec::new(), Ty::Option(Box::new(Ty::Int))),
        (Ty::Str, "split") => (Shared, vec![Ty::Str], Ty::Vec(Box::new(Ty::Str))),
        (Ty::Str, "byte_at") => (Shared, vec![Ty::Int], Ty::Option(Box::new(Ty::Int))),
        (Ty::Str, "slice") => (
            Shared,
            vec![Ty::Int, Ty::Int],
            Ty::Option(Box::new(Ty::Str)),
        ),
        _ => return None,
    };
    Some((mode, Ty::Function(params, Box::new(result))))
}

fn borrowed_item(item: &Ty) -> Ty {
    Ty::Option(Box::new(Ty::Ref {
        mutable: false,
        inner: Box::new(item.clone()),
    }))
}
