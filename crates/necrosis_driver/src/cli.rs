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

    /// Check source for design and accessibility problems.
    #[command(visible_alias = "lint")]
    Autopsy {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Treat design and accessibility warnings as errors.
        #[arg(long)]
        strict: bool,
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

    /// Preview a checked surface in a browser, native window, or both.
    Preview {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Enable the browser target.
        #[arg(long, required_unless_present = "native")]
        web: bool,
        /// Enable the native target in a build with native-preview.
        #[arg(long, requires = "surface")]
        native: bool,
        /// Select the entry surface.
        #[arg(long)]
        surface: Option<String>,
        /// Select a zero-argument browser root when both targets are enabled.
        #[arg(long, requires_all = ["web", "native"])]
        web_surface: Option<String>,
        /// Initialize a native pulse with PATH=VALUE. Use str: to force a string.
        #[arg(long = "pulse", value_name = "PATH=VALUE", requires = "native")]
        pulses: Vec<String>,
        /// Loopback port for the browser target (zero selects an available port).
        #[arg(long, default_value_t = 8917, requires = "web")]
        port: u16,
        /// Suppress browser launch. With the native target alone, validate without a window.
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
