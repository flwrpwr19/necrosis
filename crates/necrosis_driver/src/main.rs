//! Necrosis command-line driver.

#![deny(unsafe_code)]

mod cli;
mod cmd;

use std::io::{self, IsTerminal};
use std::process::ExitCode;

use clap::Parser;

use cli::{Cli, Command};
use cmd::check::{check, Mode};

fn main() -> ExitCode {
    let cli = Cli::parse();
    let color = !cli.no_color && io::stdout().is_terminal();
    let result = match cli.command {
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
        Command::Build {
            path,
            web: true,
            surface,
        } => cmd::web::compile(&path, surface.as_deref(), color),
        Command::Build { path, .. } => cmd::build::compile(
            &path,
            color,
            std::env::var_os("NECROSIS_DUMP_MIR").is_some_and(|value| value == "1"),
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
        Command::Run { path } => return finish(cmd::build::run(&path, color)),
        Command::Test { path, lib } => cmd::build::cultures(&path, color, lib),
        Command::Clean => cmd::clean().map(|()| true),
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
