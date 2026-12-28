//! Necrosis command-line driver.

#![deny(unsafe_code)]

mod cli;
mod cmd;

use std::io::{self, IsTerminal};
use std::process::ExitCode;

use clap::Parser;

use cli::{Cli, Command, PackageCommand};
use cmd::check::{check, Mode};

fn main() -> ExitCode {
    // First of all, as an update may replace the file of this driver while it runs.
    necrosis_codegen::compiler_identity();
    let cli = Cli::parse();
    let color = !cli.no_color && io::stdout().is_terminal();
    let result = match cli.command {
        Command::Lsp => cmd::lsp::serve(),
        Command::New { dir } => cmd::new::scaffold(&dir).map(|()| true),
        Command::Check {
            path,
            syntax_only,
            reactivity,
        } => check(
            &path,
            color,
            if syntax_only {
                Mode::Syntax
            } else if reactivity {
                Mode::Reactivity
            } else {
                Mode::Semantic
            },
        )
        .map(|checked| checked.success),
        Command::Autopsy { path, strict } => {
            check(&path, color, Mode::Autopsy { strict }).map(|checked| checked.success)
        }
        Command::Mir { path, verify, bin } => cmd::build::mir(&path, verify, bin.as_deref(), color),
        Command::Dump { stage, paths } => cmd::dump::write(stage, &paths).map(|()| true),
        Command::Build {
            path,
            web: true,
            surface,
            ..
        } => cmd::web::compile(&path, surface.as_deref(), color),
        Command::Build {
            path, native, wasm, ..
        } => cmd::build::compile(
            &path,
            &native,
            color,
            std::env::var_os("NECROSIS_DUMP_MIR").is_some_and(|value| value == "1"),
            wasm,
        ),
        Command::Watch {
            path,
            surface,
            port,
            ..
        } => cmd::watch::serve(&path, surface.as_deref(), color, port, false).map(|()| true),
        Command::Preview {
            path,
            native: true,
            web,
            surface,
            web_surface,
            pulses,
            port,
            no_open,
        } => cmd::native_preview::open(
            &path,
            surface.as_deref(),
            &pulses,
            color,
            no_open,
            web.then_some((web_surface.as_deref(), port)),
        ),
        Command::Preview {
            path,
            surface,
            port,
            no_open,
            ..
        } => cmd::watch::serve(&path, surface.as_deref(), color, port, !no_open).map(|()| true),
        Command::Run { path, native, args } => {
            return finish(cmd::build::run(&path, &native, &args, color))
        }
        Command::Test(args) => cmd::culture::run(&args, color),
        Command::Fmt { path, check } => cmd::format(&path, check),
        Command::Doc { path, open } => cmd::document(&path, color, open),
        Command::Package(operation) | Command::Debride { operation } => match operation {
            PackageCommand::Add {
                project,
                source,
                version,
            } => cmd::packages(necrosis_pkg::add(&project, &source, version.as_deref())),
            PackageCommand::Remove { project, name } => {
                cmd::packages(necrosis_pkg::remove(&project, &name))
            }
            PackageCommand::Update { project } => cmd::packages(necrosis_pkg::update(&project)),
        },
        Command::Clean => cmd::clean().map(|()| true),
        Command::Cache { operation } => cmd::cache::run(operation.as_ref()).map(|()| true),
    };

    finish(result.map(|success| {
        if success {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }
    }))
}

fn finish(result: io::Result<ExitCode>) -> ExitCode {
    match result {
        Ok(code) => code,
        Err(error) => {
            eprintln!("ERROR [lesion: E901]\n  {error}");
            ExitCode::FAILURE
        }
    }
}
