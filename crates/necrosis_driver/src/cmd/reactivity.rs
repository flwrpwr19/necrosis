use std::io;

use necrosis_check::Report;
use necrosis_diags::{SourceMap, Span};
use necrosis_infer::PulseProjection;
use necrosis_react::{RegionKind, SurfacePlan};
use necrosis_resolve::{query::Database, Module};

pub(super) fn inspect(
    database: &mut Database,
    modules: &[Module],
    sources: &SourceMap,
) -> io::Result<Report> {
    let analysis = match necrosis_check::analyze(database, modules) {
        Ok(analysis) => analysis,
        Err(report) => return Ok(report),
    };
    let plans = necrosis_react::lower(&analysis.resolved, &analysis.inferred)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "surface lowering failed"))?;
    print(sources, &plans);
    Ok(analysis.report)
}

fn print(sources: &SourceMap, plans: &[SurfacePlan]) {
    if plans.is_empty() {
        println!("no surface declarations");
    }
    for plan in plans {
        println!(
            "surface {} at {}",
            plan.name,
            location(sources, plan.declaration)
        );
        for (id, region) in plan.regions().iter().enumerate() {
            let kind = match region.kind {
                RegionKind::Derived => "derived",
                RegionKind::Ambient => "ambient",
                RegionKind::Element => "element",
                RegionKind::Property => "property",
                RegionKind::When => "when",
            };
            print!("  #{id} {kind}");
            if !region.label.is_empty() {
                print!(" {}", region.label);
            }
            print!(" at {}", location(sources, region.span));
            if let Some(parent) = region.parent {
                print!(" in #{parent}");
            }
            if let Some(child) = region.child_surface {
                print!(" constructs {}", location(sources, child));
            }
            println!();
            for pulse in &region.pulses {
                print!("    reads pulse {}", location(sources, pulse.declaration));
                for projection in &pulse.projections {
                    match projection {
                        PulseProjection::Field(name) => print!(".{name}"),
                        PulseProjection::Index(index) => print!("[{index}]"),
                        PulseProjection::AnyIndex => print!("[*]"),
                        PulseProjection::Slice => print!("[..]"),
                    }
                }
                println!();
            }
            for (name, spans) in [("derived", &region.derived), ("ambient", &region.ambient)] {
                for &span in spans {
                    if let Some(input) = plan.regions().iter().position(|node| node.span == span) {
                        println!("    reads {name} #{input}");
                    } else {
                        println!("    reads {name} {}", location(sources, span));
                    }
                }
            }
            if region.opaque {
                println!(
                    "    invalidates conservatively on changes because some reads are unknown"
                );
            }
        }
    }
}

fn location(sources: &SourceMap, span: Span) -> String {
    let (line, column) = sources.line_col(span.file, span.start);
    format!("{}:{line}:{column}", sources.name(span.file))
}
