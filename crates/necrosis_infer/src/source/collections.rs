//! Type signatures for standard collection methods.

use super::methods::MethodReceiver;
use crate::Ty;

pub(super) fn method(receiver: &Ty, name: &str) -> Option<(MethodReceiver, Ty)> {
    use MethodReceiver::{Mutable, Shared};

    let (mode, params, result) = match (receiver, name) {
        (Ty::Vec(item), "push") => (Mutable, vec![(**item).clone()], Ty::Void),
        (Ty::Vec(item), "pop") => (Mutable, Vec::new(), Ty::Option(item.clone())),
        (Ty::Vec(item), "get") => (Shared, vec![Ty::Int], borrowed_item(item)),
        (Ty::Map(key, value), "insert") => {
            (Mutable, vec![(**key).clone(), (**value).clone()], Ty::Void)
        }
        (Ty::Map(key, value), "get") => (Shared, vec![(**key).clone()], borrowed_item(value)),
        (Ty::Vec(_) | Ty::Map(..) | Ty::Str, "len") => (Shared, Vec::new(), Ty::Int),
        (Ty::Vec(_) | Ty::Map(..), "is_empty") => (Shared, Vec::new(), Ty::Bool),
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
