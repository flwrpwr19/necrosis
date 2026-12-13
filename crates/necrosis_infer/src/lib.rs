//! Type inference for Necrosis.

#![deny(unsafe_code)]

mod solver;
mod types;

pub use solver::{BindingMode, Scheme, Solver, TypeError};
pub use types::{Ty, Var};

mod source;

pub use source::{
    complete_methods, infer, widget_properties, BindingTypes, Inferred, MethodReceiver,
    PulseDependency, PulseProjection, TextStyle,
};
