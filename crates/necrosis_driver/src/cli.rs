use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(about = "The Necrosis language toolchain")]
pub(crate) struct Cli {
    /// Disable color in pathology reports.
    #[arg(long, global = true)]
    pub(crate) no_color: bool,

    #[command(subcommand)]
    pub(crate) command: Command,
}

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Scaffold a project in a new or empty directory.
    #[command(visible_alias = "genesis")]
    New { dir: PathBuf },

    /// Check a source file or a directory of tomes.
    #[command(visible_alias = "biopsy")]
    Check {
        #[arg(default_value = ".")]
        path: PathBuf,
    },

    /// Check syntax and report when code generation is available.
    Build {
        #[arg(default_value = ".")]
        path: PathBuf,
    },

    /// Check syntax in preparation for running the program.
    Run {
        #[arg(default_value = ".")]
        path: PathBuf,
    },

    /// Remove the current project's target directory.
    Clean,
}
