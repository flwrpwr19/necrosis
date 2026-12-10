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

    /// Check syntax, names, types, and ownership in a file or directory.
    #[command(visible_alias = "biopsy")]
    Check {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Run the parser only.
        #[arg(long)]
        syntax_only: bool,
        /// Print the typed surface invalidation plan.
        #[arg(long, conflicts_with = "syntax_only")]
        reactivity: bool,
    },

    /// Compile a native executable or a web document.
    Build {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Emit HTML and CSS, with WASM for supported interactive regions.
        #[arg(long)]
        web: bool,
        /// Select a zero-argument surface as the web entry point.
        #[arg(long, requires = "web")]
        surface: Option<String>,
    },

    /// Watch a web surface and patch connected pages after source edits.
    Watch {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Enable the web target.
        #[arg(long, required = true)]
        web: bool,
        /// Select a zero-argument surface as the web entry point.
        #[arg(long)]
        surface: Option<String>,
        /// Loopback port (zero selects an available port).
        #[arg(long, default_value_t = 8917)]
        port: u16,
    },

    /// Open a live browser preview of a web surface.
    Preview {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Enable the web target.
        #[arg(long, required = true)]
        web: bool,
        /// Select a zero-argument surface as the web entry point.
        #[arg(long)]
        surface: Option<String>,
        /// Loopback port (zero selects an available port).
        #[arg(long, default_value_t = 8917)]
        port: u16,
        /// Serve the preview without launching a browser.
        #[arg(long)]
        no_open: bool,
    },

    /// Compile and run a native executable.
    Run {
        #[arg(default_value = ".")]
        path: PathBuf,
    },

    /// Run culture blocks.
    #[command(visible_alias = "culture")]
    Test {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Run only cultures in application tomes.
        #[arg(long)]
        lib: bool,
    },

    /// Remove the current project's target directory.
    Clean,
}
