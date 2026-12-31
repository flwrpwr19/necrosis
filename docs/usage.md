# Necrosis

Necrosis is an experimental programming language for native desktop
applications and websites. It combines a systems-language core for
application logic with built-in declarative UI, reactive state, and design
tokens.

The Rust toolchain scaffolds projects and checks syntax, names, types, and
ownership for supported parts of the language.

## Editor integration

Configure an LSP client to launch `necrosis lsp` over standard input and
output for `.nc` files. The server checks the current editor buffer and
publishes syntax, semantic, ownership, and design diagnostics as you type.
The client can request a document outline, format the open buffer, or jump
from a resolved name to its declaration. Definition jumps work in local
scopes, across project files, and into cached packages. Built-in names and
compiler-embedded library sources have no file to open. Hover shows
inferred binding types, declaration signatures, attached `///` comments,
and declared design token values, including theme variants. Formatting
uses the same rules as `necrosis fmt`.

Completion suggests built-in widget properties in surface bodies and named
arguments, including event handlers. At `token.`, it suggests design tokens
visible from the current tome. Method completion uses graft implementations
and generic graft bounds for the receiver. The server repairs common
incomplete call syntax when computing these suggestions. Method
suggestions require the resulting project snapshot to resolve.

Quick fixes prefix unused vessel names with `_`, fill a missing record
field when its type has a supported literal default, and suggest black or
white for a color token when the change resolves a contrast warning.

Find References includes import paths and uses in the active project's
native, test, or web target. The editor can include the declaration in the
results. References inside string interpolation and ambiguous expression
ranges are skipped.

Rename proposes workspace edits for surfaces, design-token names, and
vessels. It checks the native, web, and test targets for name collisions
and changes in how references resolve. Use the declaration or a use with
the original spelling when a symbol has an explicit import alias. Rename
returns an error when a reference cannot be located precisely.

For a project with a `Necrosis.toml`, the server checks the relevant native,
test, or web tomes together. Open buffers supply their unsaved text, including
new files. An edit updates diagnostics in other open files in the project.
Closing a file restores its saved contents for analysis. The editor reads
locked Git packages from the package cache and includes development
dependencies for test files. If the cache is incomplete, run
`necrosis check` in the project to refresh it.

## Format, document, and share code

Run `necrosis fmt` in a project to format its tomes. In CI, use
`necrosis fmt --check` to list files that need formatting. Either form accepts
a single source file or a directory.

Place a `///` comment directly above a declaration to include its description
in the HTML reference. Run `necrosis doc --open` to build and open
`target/doc/index.html`. Run `necrosis doc std` for the bundled standard
library. Surface previews use the web backend. When the generator cannot
supply a parameter, the reference page gives the reason.

Libraries publish a `src/lib.nc` and a `Necrosis.toml` with a project name
and a semantic version matching a Git tag such as `v1.2.0`. To try a local
library named `arithmetic`, run these commands in the consuming project.

```sh
necrosis add ../arithmetic --version '^1.2'
necrosis check
necrosis update
necrosis remove arithmetic
```

The same operations are available under `necrosis debride add`,
`necrosis debride remove`, and `necrosis debride update`.

For a hosted library, use `gh:OWNER/REPO` or its HTTPS or SSH URL in place of
the local path. Commit the generated `Necrosis.lock` alongside the manifest.
The compiler loads exposed declarations through imports such as
`graft arithmetic::answer;`. Cached revisions work offline. Use
`[dev-dependencies]` for libraries needed by cultures alone.

All projects of a user share the downloaded packages, so each revision is
downloaded once. They are in `pkg` in the cache folder, which
[Run a program](#run-a-program) describes, and their files are read-only. A
revision that cannot be downloaded there goes to `target/necrosis/pkg` in the
project. `necrosis clean` removes those, and leaves the shared ones. A download
with missing or cut files is fetched again. If a locked revision cannot be had,
the command fails and `Necrosis.lock` stays as it is.

## Run a program

```sh
cargo build -p necrosis_driver
./target/debug/necrosis run crates/necrosis_syntax/tests/cases/positive/fib.nc
```

Arguments after `--` go to the program, which reads them with `std::env::args()`.

```sh
./target/debug/necrosis run main.nc -- input.txt --verbose
```

Pass a file to check it on its own, or pass a directory to include its
tomes and resolve imports between them. In a project directory, `src/util/math.nc`
is available as `util::math`. The checker reports when some type or ownership
analysis is deferred. Use `check --syntax-only` to run the parser alone.

Use `check --reactivity` to inspect a surface's pulse reads, derived values,
ambient providers, and render regions. The counter fixture exercises the plan.

```sh
./target/debug/necrosis check --reactivity crates/necrosis_syntax/tests/cases/positive/counter.nc
```

A new project includes a console entry in `src/main.nc` and a themed
page in `web/main.nc`. From the project directory, run `necrosis build --web`
and `necrosis preview` to open the page. Use `necrosis watch` to serve it
without launching a browser. Both commands also accept `--web`. The web
backend includes shared tomes from `src/` and web-specific tomes from `web/`.
When `web/main.nc` exists it supplies the default entry. An explicit
`--surface NAME` selects a zero-argument project surface.

Compile a static surface to HTML and CSS with the web target.

```sh
./target/debug/necrosis build --web demo/phase4-static.nc
```

Open `demo/target/web/index.html`. The web target accepts a `main` with one
`ui::show` call or a zero-argument root selected with `--surface NAME`.
It renders initial pulse values. Button callbacks that write integer pulses
can use immutable scalar locals, `if`, and `while`, and ship as small WASM modules.
A callback with a `vessel mut` local or a `for` loop is refused with E408.
Text bindings support derived integers, Booleans, and live strings composed
from literals, conditional expressions, and `fmt::format`. Supported Boolean
expressions can also update `disabled` on buttons and inputs.

Use the web document widgets to give text a semantic HTML element.
`Heading` defaults to level 2 and accepts a static `level` from 1 to 6.
`Paragraph` renders prose and `Link` requires visible text plus a static
`href` with a relative path, fragment, or HTTP(S) URL.

```necrosis
surface Chapter {
    Heading("Language tour", level: 1)
    Paragraph("A pulse stores a value that a surface can observe.")
    Link("Standard library", href: "./std/index.html")
}
```

Reactive `when` blocks can show or hide child elements in place and toggle
supported styles on the enclosing element. Hidden inputs retain their values.

Use `necrosis preview --web demo/phase4-anatomy.nc` to open a live preview
of the bundled anatomy surfaces. Add `--no-open` to serve without launching
a browser. Use `necrosis watch --web` to serve a loopback preview that updates
after edits. For a live counter, pass
`crates/necrosis_syntax/tests/cases/positive/counter.nc` instead. Surface swaps
preserve identifiable integer pulse state and compatible, unchanged DOM nodes.
Use `necrosis preview --web demo/motion/showcase.nc` to try the spring,
staggered keyframes, and layout transitions.
`node scripts/web-motion.mjs --display` runs the visible Chromium benchmark
and reports compositor presentation rate and input-to-presentation latency.

To support browsers with CSS media queries and feature queries but without
container queries, add this to `Necrosis.toml` beside the source or at the
project root. Viewport-width conditions get a media-query fallback.
Component-relative conditions use container queries.

```toml
[web]
media-query-fallback = true
```

Run `node scripts/web-audit.mjs` with Node 22.19 or newer and Chrome to audit
the static, anatomy, and motion demos. CI requires script-free output for the
static demo and Lighthouse scores of at least 95 for performance and 100 for
accessibility and best practices on all three. Reports are written to
`target/web-lighthouse-*.json`.

`build` and `run` require complete semantic checking. On macOS ARM64
and Linux x64, `build` uses Cranelift and a system C compiler to create
an executable under `target/debug`. `run` builds it and returns its exit
status. Use `--bin NAME` to select a manifest binary. Build or run with
`--release` to use wrapping signed arithmetic and write the executable to
`target/release`.

Native builds keep the compiled object of each tome and of the runtime, and
reuse them while nothing that they depend on has changed. All projects of a user
share these objects. The cache folder is `$XDG_CACHE_HOME/necrosis` if that
variable is set, else `~/Library/Caches/necrosis` on macOS and
`~/.cache/necrosis` on Linux. Set `NECROSIS_CACHE_DIR` to an absolute path to use
another folder. A build that cannot use the folder compiles everything itself.
Projects with C code share only the runtime. Older versions kept objects in `target/.necrosis`,
`target/.necrosis-release` and `target/.necrosis-release-llvm`. Those folders
stay until `necrosis clean`.

The compiled objects may take 10 GB. Set `NECROSIS_CACHE_LIMIT_GB` to a whole
number for another limit, or to `0` for none. A build looks once a day, and when
the objects are over the limit, it removes those that were not used for the
longest time, until 85% of the limit is left. A build with a wrong value uses
10 GB, and `necrosis cache` reports it.

```sh
necrosis cache                  # the folder, what is in it, and the limit
necrosis cache prune            # apply the limit now
necrosis cache prune --dry-run  # say what that would remove
necrosis cache clear            # remove all compiled objects
necrosis cache clear --packages # and the downloaded packages
```

Do not clear the packages while a build runs, because the build may still read
them.

`prune` also removes what builds and downloads that were stopped more than a
day ago left behind. The limit does not count packages, and only `clear
--packages` removes them.

CI can keep the cache folder between runs to build faster. It must be a
folder that only the user of the builds can write to, because a build links what
it finds there into the program.

Use `--release --backend llvm` with `build` or `run` to compile native objects
with Clang's LLVM optimizer. It needs Clang 15 or newer, including Apple Clang
with opaque pointer support. Set `NECROSIS_CLANG` to select a Clang executable.
The system C compiler still supplies the linker and compiles the C runtime.
Both backends use the same release arithmetic and native C ABI.

Use `--backend own` with `build` or `run`, with or without `--release`, to
compile with the compiler that is written in Necrosis. Checks and arithmetic are
the same as with the other backends. The runtime is in Necrosis too. It
comes from the shared cache, and the program is compiled each time. This backend
builds only for the computer that it runs on. It is the only one that builds the
methods `to_float` and `to_int`, the rite `std::str::from_bytes`, and collections inside
records, lists and maps; the others report E906 for a program that uses them.

On macOS, this compiler also links the program and signs it for this computer. Such a
build needs no C compiler. One still links:

- every program on Linux
- a project with C sources
- every program when `CC` is set and not empty, as it may add options for the linker
- a program with something that our linker does not know, for example a rite in C that
  is one of the system and that our linker has no entry for

The program is not compiled a second time for that. If a build fails, the program from
the build before stays as it was.

A program for macOS has only the rites and C functions that something in it uses. Mark
a C function that is found only by its name, with `dlsym`, with
`__attribute__((used))`, or it is left out.

The compiler is `necrosis-own` in the folder of `necrosis`, as in the toolchain
packages, or the program that `NECROSIS_OWN_COMPILER` names. In the repository,
build it with the driver of the same commit. The cache tells compilers apart by the
path, time and size of that program. Name the compiler itself and not a script that
starts it, because behind a script the cache does not see that the compiler changed:

```sh
necrosis build --release compiler
NECROSIS_OWN_COMPILER="$PWD/compiler/target/release/necrosis" necrosis run --backend own hello.nc
```

Use `--target aarch64-apple-darwin` or `--target x86_64-unknown-linux-gnu`
to select an ABI explicitly. These builds write to
`target/<triple>/<profile>/`.
For a foreign target, set `NECROSIS_TARGET_CC` to a C compiler driver or
wrapper with the destination's C headers, libraries, and linker available.
`build` writes the executable for the destination system. `run` accepts
the host target.

```sh
NECROSIS_TARGET_CC=/path/to/linux-x64-cc necrosis build --release --target x86_64-unknown-linux-gnu
```

### Standalone WebAssembly

`necrosis build filter.nc --wasm` writes `target/wasm/filter.wasm`. The
module exports `main` and can call scalar helper rites in the same project.
Integer and boolean parameters and results use Wasm `i64`. Pass
JavaScript BigInts and represent booleans as `0n` or `1n`. A void
`main` has no result. A `str` parameter accepts a packed UTF-8 byte range
from the host. Write the bytes at or above the exported `input_base` and
pass `(BigInt(byteLength) << 32n) | BigInt(byteOffset)`. Grow the exported
`memory` before writing if needed, then obtain a fresh `memory.buffer`.
For multiple strings, put their ranges after the static data before calling
`main`. The module checks the ranges and uses the highest endpoint as the
start of scratch space. The host supplies valid UTF-8, for example via
`TextEncoder`.

The standalone target supports calls, loops, branches, and integer matches.
Native targets also support `float` and `char` values. The standalone ABI
currently rejects those tissues.
Arithmetic wraps like native release builds. Division and remainder by zero
trap. Strings can pass between helper rites, concatenate with `++`, compare
by UTF-8 byte content, and return their byte length through `.len()`.
`.trim()` removes leading and trailing Unicode whitespace without copying
the remaining bytes. `.slice(start, end)` returns an `Option[str]` view
and rejects negative, reversed, out-of-range, or mid-code-point offsets.
Integer vectors support construction, `.push()`, `.len()`, iteration,
and checked indexing. Vector storage and concatenation grow linear memory
on demand. Each call to the exported `main` reuses the scratch space.
Wasm keeps the pages allocated during earlier calls, and a failed
memory allocation traps.

Programs that call `io::print`, `io::println` or `io::eprintln` require the corresponding
functions in the host's `necrosis` import namespace:

| Import | Arguments | Output |
| --- | --- | --- |
| `print_int` | An `i64` integer | One line on standard output |
| `print_bool` | An `i64` boolean | One line on standard output |
| `write_line` | Three `i32` values: stream, offset, and length | One UTF-8 line on stream 1 (stdout) or 2 (stderr) |
| `write` | Three `i32` values: stream, offset, and length | UTF-8 text on stream 1, with no line ending |

For `write_line` and `write`, read the given byte range from the module's
exported `memory`. For `write_line`, append the line ending in the host. Treat that range as read-only.
Read the current `memory.buffer` on each callback because growth can
replace the buffer. Copy any bytes you need to keep after the callback.
Callbacks must return before invoking `main` again on the same instance
when the program uses a scratch arena or host-supplied strings. In
JavaScript, use `>>> 0` for unsigned offsets and lengths.
`panic(message)` calls `write_line` on stderr with the message, then traps.
`assert_eq` traps when its integer, boolean, or string operands differ.
Modules only import the callbacks they use.

The project must pass verified MIR lowering. String results at the
`main` boundary, allocating string transforms other than concatenation,
stream and file I/O, C imports, vector `.get()` and `.pop()`, and other
collection and ownership types are outside the current standalone target.

Run `necrosis mir <path>` to emit canonical textual MIR without generating
machine code. Use `necrosis mir --verify <file>` to verify that text.
The [bootstrap reader](../bootstrap/README.md) consumes the same text
and turns it into C.

To inspect the intermediate representation, set `NECROSIS_DUMP_MIR=1` when running
`necrosis build <path>`. The driver writes `target/mir.dot` under the
project directory, or beside a single source file. Native release and
standalone Wasm builds show the optimized graph. The scalar pass inlines
short arithmetic rites, folds wrapping constants, and removes dead values
and unreachable blocks. Debug builds retain checked arithmetic and the
original graph.

Run `necrosis test` to execute `culture` blocks in the project and its
`tests/` directory. Use `necrosis test --lib` for cultures in the application
tomes. List the available names with `necrosis test --list`. Names include
the module path, such as `tests::integration::addition`. Use `--filter addition`
for a substring match or `--filter tests::integration::addition --exact` for a
single culture.

`--fixtures DIR` gives each selected culture a fresh working directory containing
the files in DIR. Fixture trees can contain regular files and directories.
`--timings` prints each culture’s elapsed time to stderr, including compilation,
fixture setup, and execution. `--junit target/cultures.xml` writes a CI report
for the selected cases, including failed assertions and runner errors.

The compiler bundles standard tomes for console and file I/O, formatting,
collections, strings, `Option`, `Result`, and `Iterator`. See the
[standard library reference](../necrosis-spec-v0.3.md#8-standard-library-std)
for supported operations.

### Native primitive values

Native `float` values use IEEE 754 binary64 for arithmetic, comparison,
record fields, and rite arguments and results. Floating-point division
follows IEEE 754 even when the denominator is zero. Integer overflow and
division rules are described in [Arithmetic](arithmetic.md). A native
`char` is one Unicode scalar. `io::println` prints floats in decimal and
characters as UTF-8. Both types can appear in records, vectors, and
`Option` and `Result` payloads. The C interop ABI accepts integer parameters
and integer or void results.

## Preview a native surface

Run the checked native counter from the workspace root.

```sh
cargo run --locked -p necrosis_driver --features native-preview -- \
  preview --native demo/phase5-native.nc --surface CounterView \
  --pulse model.count=0 --pulse model.name=Ada
```

Use `--no-open` to validate the mount without a window. Seeds are optional. Pulse values accept integers, booleans, and strings. Prefix a value with `str:` to preserve numeric-looking or boolean-looking text. The native preview supports built-in widgets and child surfaces with scalar literals, forwarded pulses, and callbacks. Native callbacks support pulse assignment, conditionals, and early returns. A native window reloads after a successful source edit and keeps the last good surface through errors. Pulse values survive reloads when their paths and types match. New or type-changed pulses start at zero, false, or the empty string unless a compatible seed is supplied. Focus, caret, and scroll positions reset on replacement.

On macOS, the preview exposes visible controls to VoiceOver. Add `label:` to each
input and run `necrosis autopsy --strict` to catch missing or blank labels.
See the [VoiceOver smoke checklist](a11y.md).

Run the motion showcase against both backends with the same source.

```sh
cargo run --locked -p necrosis_driver --features native-preview -- \
  preview --native --web demo/motion/showcase.nc --surface Showcase
```

Native preview reads the macOS reduced-motion preference when it opens.
Set `NECROSIS_REDUCED_MOTION=1` to exercise reduced motion in the native view.

### Preview both targets

```sh
cargo run --locked -p necrosis_driver --features native-preview -- \
  preview --native --web demo/phase5-dual.nc --surface PreviewCounter --port 0
```

This opens a native window and the web preview for the same counter. Both reload from the source file and keep their own pulse values. `--surface` selects the native root. The web preview uses the project's `ui::show` entry or its sole zero-argument surface. Use `--web-surface NAME` to select a different zero-argument web root.

With both targets enabled, `--no-open` prints the browser URL and still opens the native window. Closing the native window stops the loopback server.

## Develop

Open the Phase 5 renderer example on macOS or a Linux X11 display.

```sh
cargo run --locked -p necrosis_ui_gpu --features window --example window
```

Pass `-- --smoke-test` to exit after presenting, reusing, and resizing the retained frame.

```sh
./scripts/ci.sh
./demo/phase0.sh
./demo/phase1.sh
./demo/phase2.sh
./demo/phase3.sh
cargo bench --locked -p necrosis_check --bench check
```

- [Language specification](../necrosis-spec-v0.3.md)
- [Roadmap](../necrosis-plan-v0.1.md)
- [Website development](../website/README.md)
- [Maintainer notes](maintainer-notes.md)
- [Phase 1 check benchmark](perf/phase1.md)
