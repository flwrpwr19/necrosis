use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "necrosis", version, about = "The Necrosis language toolchain")]
pub(crate) struct Cli {
    /// Disable color in pathology reports.
    #[arg(long, global = true)]
    pub(crate) no_color: bool,

    #[command(subcommand)]
    pub(crate) command: Command,
}

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Serve editor diagnostics, symbols, and formatting over standard I/O.
    Lsp,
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

    /// Emit or verify the versioned textual MIR used during bootstrap.
    Mir {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Verify a textual MIR file instead of compiling Necrosis source.
        #[arg(long, conflicts_with = "bin")]
        verify: bool,
        /// Select a binary target when compiling a project.
        #[arg(long)]
        bin: Option<String>,
    },

    /// Write one compiler stage as text, to compare with the compiler in Necrosis.
    #[command(hide = true)]
    Dump {
        #[arg(value_enum)]
        stage: Stage,
        #[arg(required = true)]
        paths: Vec<PathBuf>,
    },

    /// Compile a native executable, a WebAssembly module, or a web document.
    Build {
        #[arg(default_value = ".")]
        path: PathBuf,
        #[command(flatten)]
        native: NativeArgs,
        /// Emit HTML and CSS, with WASM for supported interactive regions.
        #[arg(long, conflicts_with_all = ["bin", "release", "backend", "target"])]
        web: bool,
        /// Emit a standalone module with a scalar or void main export.
        #[arg(long, conflicts_with_all = ["web", "release", "backend", "target"])]
        wasm: bool,
        /// Select a zero-argument surface as the web entry point.
        #[arg(long, requires = "web")]
        surface: Option<String>,
    },

    /// Watch a web surface and patch connected pages after source edits.
    Watch {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Enable the web target.
        #[arg(long)]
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
        #[arg(long)]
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
        #[arg(long, default_value_t = 8917)]
        port: u16,
        /// Suppress browser launch. With the native target alone, validate without a window.
        #[arg(long)]
        no_open: bool,
    },

    /// Compile and run a native executable.
    Run {
        #[arg(default_value = ".")]
        path: PathBuf,
        #[command(flatten)]
        native: NativeArgs,
        /// Arguments for the program itself, written after `--`.
        #[arg(last = true, value_name = "ARGS")]
        args: Vec<std::ffi::OsString>,
    },

    /// Run culture blocks.
    #[command(visible_alias = "culture")]
    Test(CultureArgs),

    /// Format a Necrosis file or all tomes in a directory.
    #[command(visible_alias = "necrotize")]
    Fmt {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// List files that need formatting and exit unsuccessfully if any differ.
        #[arg(long)]
        check: bool,
    },

    /// Generate HTML documentation for a project or the bundled std library.
    #[command(visible_alias = "pathology")]
    Doc {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Open the generated index in the default browser.
        #[arg(long)]
        open: bool,
    },

    #[command(flatten)]
    Package(PackageCommand),

    /// Manage Git package dependencies.
    Debride {
        #[command(subcommand)]
        operation: PackageCommand,
    },

    /// Remove the current project's target directory.
    Clean,

    /// Show, prune, or clear the build cache that all projects share.
    Cache {
        #[command(subcommand)]
        operation: Option<CacheCommand>,
    },
}

#[derive(Subcommand)]
pub(crate) enum CacheCommand {
    /// Remove the oldest objects over the limit, and what stopped builds left.
    Prune {
        /// Say what would be removed, and remove nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// Remove all objects.
    Clear {
        /// Remove the downloaded packages too.
        #[arg(long)]
        packages: bool,
    },
}

#[derive(Clone, Copy, clap::ValueEnum)]
pub(crate) enum Stage {
    Tokens,
    Tree,
    /// Each path is a manifest of projects rather than a source file.
    Symbols,
    /// Each path is a manifest of projects here too.
    Types,
    Ownership,
    Mir,
}

// Each boolean represents an independent command-line switch.
#[allow(clippy::struct_excessive_bools)]
#[derive(clap::Args)]
pub(crate) struct CultureArgs {
    #[arg(default_value = ".")]
    pub(crate) path: PathBuf,
    /// Run only cultures in application tomes.
    #[arg(long)]
    pub(crate) lib: bool,
    /// Select cultures whose module-qualified name contains this string.
    #[arg(long, value_name = "NAME")]
    pub(crate) filter: Option<String>,
    /// Require a complete module-qualified name.
    #[arg(long, requires = "filter")]
    pub(crate) exact: bool,
    /// Print matching names without compiling or running the cultures.
    #[arg(long, conflicts_with_all = ["timings", "junit", "fixtures"])]
    pub(crate) list: bool,
    /// Print per-culture build and run time to stderr.
    #[arg(long)]
    pub(crate) timings: bool,
    /// Give each culture a private working copy of this fixture directory.
    #[arg(long, value_name = "DIR")]
    pub(crate) fixtures: Option<PathBuf>,
    /// Write a JUnit XML report for this run.
    #[arg(long, value_name = "FILE")]
    pub(crate) junit: Option<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum NativeBackend {
    Cranelift,
    Llvm,
    Own,
}

#[derive(clap::Args)]
pub(crate) struct NativeArgs {
    /// Select a binary target by name.
    #[arg(long, value_name = "NAME")]
    pub(crate) bin: Option<String>,
    /// Optimize native code with wrapping signed arithmetic.
    #[arg(long)]
    pub(crate) release: bool,
    /// Select the native backend. LLVM uses Clang and requires --release. Own uses the
    /// compiler written in Necrosis, and builds only for this computer.
    #[arg(long, value_enum)]
    pub(crate) backend: Option<NativeBackend>,
    /// Select aarch64-apple-darwin or x86_64-unknown-linux-gnu.
    #[arg(long, value_name = "TRIPLE")]
    pub(crate) target: Option<necrosis_codegen::Target>,
}

impl NativeArgs {
    /// Whether our own compiler makes the native code.
    pub(crate) fn is_own(&self) -> bool {
        self.backend == Some(NativeBackend::Own)
    }
}

#[derive(Subcommand)]
pub(crate) enum PackageCommand {
    /// Add a library from a Git repository.
    Add {
        source: String,
        #[arg(long, value_name = "REQUIREMENT")]
        version: Option<String>,
        #[arg(long, default_value = ".")]
        project: PathBuf,
    },

    /// Remove a dependency from the project.
    Remove {
        name: String,
        #[arg(long, default_value = ".")]
        project: PathBuf,
    },

    /// Refresh Git dependencies within their version constraints.
    Update {
        #[arg(long, default_value = ".")]
        project: PathBuf,
    },
}
