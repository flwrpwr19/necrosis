use std::fmt::Write as _;

use crate::{Program, Terminator};

impl Program {
    /// Render the program's basic blocks and edges as a Graphviz graph.
    #[must_use]
    pub fn to_dot(&self) -> String {
        let mut graph = String::from("digraph mir {\n  node [shape=box];\n");
        // Formatting into a String has no write errors.
        for function in &self.functions {
            let id = function.symbol.0;
            let name = function
                .name
                .replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('\n', "\\n");
            let _ = writeln!(graph, "  subgraph cluster_f{id} {{\n    label=\"{name}\";");
            for (index, block) in function.blocks.iter().enumerate() {
                let _ = write!(graph, "    f{id}_b{index} [label=\"bb{index}\\l");
                for instruction in &block.instructions {
                    let _ = write!(graph, "{:?}\\l", instruction.kind);
                }
                let _ = writeln!(graph, "{:?}\\l\"];", block.terminator);
                match block.terminator {
                    Terminator::Jump(to) => {
                        let _ = writeln!(graph, "    f{id}_b{index} -> f{id}_b{};", to.0);
                    }
                    Terminator::Branch { yes, no, .. } => {
                        let _ = writeln!(
                            graph,
                            "    f{id}_b{index} -> f{id}_b{} [label=\"true\"];",
                            yes.0
                        );
                        let _ = writeln!(
                            graph,
                            "    f{id}_b{index} -> f{id}_b{} [label=\"false\"];",
                            no.0
                        );
                    }
                    Terminator::Switch {
                        ref cases,
                        otherwise,
                        ..
                    } => {
                        for &(key, target) in cases {
                            let _ = writeln!(
                                graph,
                                "    f{id}_b{index} -> f{id}_b{} [label=\"{key}\"];",
                                target.0
                            );
                        }
                        let _ = writeln!(
                            graph,
                            "    f{id}_b{index} -> f{id}_b{} [label=\"default\"];",
                            otherwise.0
                        );
                    }
                    Terminator::Return(_) | Terminator::Panic(_) | Terminator::Extern => {}
                }
            }
            graph.push_str("  }\n");
        }
        graph.push_str("}\n");
        graph
    }
}
