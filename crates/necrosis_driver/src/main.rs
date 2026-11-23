//! Necrosis command-line driver.

#![deny(unsafe_code)]

mod cli;
mod cmd;

use std::io::{self, IsTerminal};
use std::process::ExitCode;

use clap::Parser;

use cli::{Cli, Command};

fn main() -> ExitCode {
    let cli = Cli::parse();
    let color = !cli.no_color && io::stdout().is_terminal();
    let result = match cli.command {
        Command::New { dir } => cmd::new::scaffold(&dir).map(|()| true),
        Command::Check { path, syntax_only } => cmd::check::check(&path, color, syntax_only),
        Command::Run { path } => cmd::check::check(&path, color, true),
        Command::Build { path } => {
            let result = cmd::check::check(&path, color, true);
            if matches!(result, Ok(true)) {
                println!("build: codegen lands in Phase 3 (first pulse)");
            }
            result
        }
        Command::Clean => cmd::clean().map(|()| true),
    };

    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("ERROR [lesion: E901]\n  {error}");
            ExitCode::FAILURE
        }
    }
}
