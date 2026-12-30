# The compiler in Necrosis

This project will replace the Rust front end. It holds the lexer, the parser,
name resolution, the type checker, the check of moves and borrows and the
lowering to MIR without surfaces today. [`bootstrap/`](../bootstrap/README.md)
turns that MIR into C. Together they compile themselves, from C seeds and without
Rust:

```sh
./bootstrap/build.sh bootstrap/target/clean
```

The Rust compiler can also build it, and stays the reference for its output.

```sh
cargo build -p necrosis_driver
target/debug/necrosis build --release compiler
compiler/target/release/necrosis tokens showcase/src/main.nc
compiler/target/release/necrosis tree showcase/src/main.nc
```

`tokens` writes each token as its kind, byte span and text, then each lesion.
`tree` writes the syntax tree with one node per line, indented under its parent,
then each lesion. `None` marks an optional part that is absent. `necrosis dump`
writes the same from the Rust compiler. It is hidden from the help because only
this comparison uses it.

`symbols` reads manifests instead, which list the tomes of whole projects.
[`project.nc`](src/project.nc) describes them. It writes the declarations,
variants, imports, exports and uses of each project, then its lesions. Surfaces
and design tokens are not supported yet. A project that has one gets a `refused`
line with the place of the first, and nothing else.

`types` reads the same manifests. It writes the type of every symbol, the trees
with the type of each expression and the target of each method call, the places
that the checker defers, and its lesions. A project whose names do not resolve
has only those lesions.

`ownership` writes the bodies that the check of moves and borrows leaves out, and
its lesions. A project with an error in its names or types has nothing there.

`mir` writes the program that the backends would get, in the text format of the
Rust compiler's MIR. A project with an error, or with a place that the checker
defers, has nothing there. One that the lowering does not support has one `E904`
line with the first reason.

## Native code

`native` writes an object file for macOS on ARM64, or for Linux on x64. No C compiler
or other code generator takes part in that.

```sh
compiler/target/release/necrosis native MANIFEST OUTPUT [--release|--runtime] [--target TARGET] [--fits RUNTIME] [--link OBJECT]...
```

It reads the first project of the manifest. `--release` lets arithmetic wrap. It also
runs a last call of a rite to itself as a loop, if all parameters and locals of the
rite are `int`, `float` or `bool` and it borrows none of them. Endless recursion of this
kind runs on instead of running out of stack. Any other rite still uses stack for each
call.
The target is `aarch64-apple-darwin`, unless `--target` names `x86_64-unknown-linux-gnu`.
A program also needs the runtime, which is one object and is in Necrosis. The driver keeps
that object in the shared cache. On macOS it names it with `--link`, and `OUTPUT` is then the
finished program. Such a build starts only the driver and this compiler, if the project has
no C sources and `CC` is not set. If our linker does not know something in the objects,
`OUTPUT` is the object of the project, the reason is on stderr, and the exit code is 3. If
`OUTPUT` cannot be written, also by `link`, the reason is on stderr and the exit code is 4.
The file may then have a part of its bytes.

`link` drops the code that nothing uses, and takes code whose last instruction is a call to
end there. Assembly where such a call returns to a label right after it can therefore not be
linked by hand with `necrosis-own link`: what follows the label may be gone or somewhere else.
`cc -Wl,-dead_strip` behaves alike.

After exit code 3 the driver has the C compiler link, as it always does on Linux, for a
project with C sources and where `CC` is set:

```sh
export NECROSIS_OWN_COMPILER="$PWD/compiler/target/release/necrosis"
necrosis build --backend own crates/necrosis_syntax/tests/cases/positive/fib.nc
```

The sources of the runtime are a part of the driver, so a change in `runtime/` needs a new
driver. It also needs a new `RUNTIME_SOURCES` in [`main.nc`](src/main.nc): the compiler knows
how the runtime lays out its values. The driver passes the value of its own sources with
`--fits`, and a compiler with another one refuses to work. This test gives the new value:

```sh
cargo test -p necrosis_codegen own::
```

This script reads the sources each time, and does not use the cache:

```sh
python3 scripts/native-backend.py --build crates/necrosis_syntax/tests/cases/positive/fib.nc fib
```

`--build` also takes a folder with the tomes of a project, such as `compiler/src`:
the compiler builds itself this way.

[`runtime/`](../runtime/src) is the whole runtime of these programs: memory, collections,
owned values, joining, comparing, cutting, splitting and reading texts, their upper case,
writing numbers and floats, printing, lesions, files, input, and arguments. There is no C in
it, and it calls only the library of the system. Programs from Cranelift, LLVM and the
generated C have a runtime in C instead.

`--runtime` compiles it: the rites of [`memory.nc`](../runtime/src/memory.nc) that load and
store, and `state` and `high`, are then single instructions, rites may have the names of the
runtime, there is no `main`, and arithmetic wraps. No other project has these. The runtime
also gets those passes of release mode that make it faster: [`typing.nc`](src/typing.nc)
names them.
[`unicode.nc`](../runtime/src/unicode.nc) is generated by
`crates/necrosis_syntax/tests/compiler_unicode.rs`, and
[`powers.nc`](../runtime/src/powers.nc) by `scripts/float-powers.py --write`.

The backend supports everything that MIR has. It still refuses a program for a rite in
C whose name the runtime uses.

[`native.nc`](src/native.nc) writes the steps of each rite, which are the same for both
processors. [`arm64.nc`](src/arm64.nc) or [`x64.nc`](src/x64.nc) makes machine code of
them, and [`macho.nc`](src/macho.nc) or [`elf.nc`](src/elf.nc) the object file.

[`lifetimes.nc`](src/lifetimes.nc) finds from where to where each value of a rite is
used, and [`frames.nc`](src/frames.nc) gives the values registers in that order. One
that gets no register stays on the stack. On ARM64, `fib(40)` takes 0.13 s, against
0.34 s with Cranelift and 0.16 s with LLVM. The compiler compiles itself in 0.29 s,
against 0.22 s built through LLVM and 0.39 s built with Cranelift.

Without `--build`, the script compares programs with the Rust compiler's builds in
debug and release mode: their output, lesions, exit codes and leaks. It also lets the
compiler rebuild itself and compares the two object files. CI runs it on macOS with
ARM64 and on Linux with x64.

On macOS with ARM64, our own linker makes the programs, and the script fails for one that
it refuses. The compiler then also links itself, to the same program each time. `cc` links
the programs with C sources, and with `--linker cc` all of them. The output counts what
each has linked. `--build` uses our linker too, so it also fails for a program that calls a
function of the system that is not in the list of names in [`link.nc`](src/link.nc).
`--linker cc` builds such a program.

On a Mac with ARM64, `--target x86_64-unknown-linux-gnu` compares the code for x64: the
script moves it into programs for macOS, which Rosetta runs. `--sanitize` has the runtime take
each block with `malloc` and links AddressSanitizer. Our machine code has no checks by it, so it
sees only a block that is released twice or wrongly, and calls such as `memcpy` with released
memory. `--part` compares only some of the programs, so
parts can run at the same time, and `--first-seed` picks other random programs. `--part memory`
also calls the runtime in C, under other names, and compares what the two give. That and
`--sanitize` are the only uses of C here besides the C sources of the test programs.

## Comparing with Rust

```sh
python3 scripts/compiler-parity.py
```

The script runs both compilers over the repository's `.nc` files, the native
goldens, the documentation examples, generated malformed text, damaged copies of
real programs, random syntax, both sides of every nesting and chain limit, and
both sides of every Unicode range edge. It prints the matches per stage and
fails if any program differs, or if no program reaches some node kind or parser
lesion. CI runs it. Pass `--compiler` to test another build, and `--stage` to run
one stage. CI also compares the MIR of the compiler that `build.sh` makes.

For the stages of whole projects, each of those programs becomes a project with the standard
library. [`compiler_projects.py`](../scripts/compiler_projects.py) adds written
cases, this compiler, the bootstrap compiler, the showcase, the programs in the
Rust checker's tests, 2,000 projects with damaged names and 2,000 with damaged
types, from fixed seeds. The script counts refused projects separately and checks
that each refusal points at a surface or design token. It fails if no compared
project reaches some lesion, symbol kind or target of name resolution, or some
lesion of the later checks.

For `mir`, the script also fails if no compared project reaches some operation or
reason to refuse. It lists the 42 reasons that no program known to pass the
checks gets, and fails if one of them turns up.

## Layout

| Tome | Contents |
| --- | --- |
| `annotations.nc` | Reads written types, aliases, bounds and signatures |
| `arena.nc` | The layout of what the compiler learns, and how to find it |
| `arm64.nc` | Steps to the instructions of ARM64, as words |
| `borrows.nc` | Each body as a graph of what happens to its vessels |
| `bounds.nc` | Decides bounds, copies and which implementation applies |
| `checker.nc` | Checks a project, one step over every item at a time |
| `coverage.nc` | Decides whether the arms of a match cover its type |
| `declarations.nc` | Declares rites, tissues, enums, grafts and methods |
| `decimals.nc` | The nearest binary64 of a decimal |
| `design_tokens.nc` | Checks the values of design tokens |
| `dump.nc` | Tokens, trees and lesions as text |
| `elf.nc` | Object files for Linux |
| `expressions.nc` | The types of statements, expressions and patterns |
| `facts.nc` | Notes on nodes, places, locals and lesions of the checker |
| `faults.nc` | The wording of the lesions of the checker |
| `graph.nc` | The layout of that graph, its scopes and the paths of fields |
| `imports.nc` | Declares the names of every tome and binds its imports |
| `kind.nc` | Token kinds as integers, in the order of Rust's `TokenKind` |
| `lesion.nc` | The wording of each lesion |
| `lexer.nc` | Source text to token and lesion tables |
| `literal.nc` | The values of literal tokens |
| `loans.nc` | Conflicts between borrows, and borrows that outlive their lender |
| `lowering.nc` | Checked rites to MIR, once for each set of types |
| `machine.nc` | The steps between MIR and the code of a processor |
| `macho.nc` | Object files for macOS |
| `mir.nc` | The layout of MIR, and its text |
| `moves.nc` | Uses of vessels that are moved or have no value |
| `names.nc` | Every name once, as an integer, and the builtins |
| `native.nc` | MIR to steps and object files, and what it does not support yet |
| `octets.nc` | The bytes of numbers and names in object files |
| `outline.nc` | One line of text for each node of a tree |
| `pairs.nc` | Makes two types agree, and settles bounds and projections |
| `parser.nc` | Tokens to a syntax tree |
| `prepare.nc` | What the checker needs from the text of a project |
| `project.nc` | Manifests, and the tomes of a project in shared tables |
| `scope.nc` | Resolves every name in a tome to a symbol |
| `shapes.nc` | The types of a rite that is being lowered, and how MIR holds them |
| `slots.nc` | The slots, temporaries and owners of a rite that is being lowered |
| `solver.nc` | Unification |
| `symbols.nc` | The names and lesions of a project as text |
| `tissues.nc` | The kinds of values that MIR tells apart |
| `tree.nc` | Node kinds and the layout of the tree |
| `types.nc` | Types as rows, and as text |
| `typing.nc` | The types, borrows and lesions of a project as text |
| `unicode.nc` | Generated identifier and whitespace ranges |
| `unsupported.nc` | The wording of what cannot be lowered |
| `values.nc` | The types of names, fields, elements and builtin methods |
| `witness.nc` | Patterns that no arm covers, and their text |
| `x64.nc` | Steps to the instructions of x64, as bytes |

Tokens are parallel integer vectors of kinds, starts and ends. Text stays in the
source until something needs it. Lesions are stored the same way.

The tree is one integer vector. A node is its kind, first and last token, detail
token, child count and children, and other nodes refer to it by its index. The
parser's cursor and its lesions live in the same vector, so each rite passes one
table.

A project has one table of tokens, one tree and one arena of rows for what the
compiler learns about it. Rows refer to each other by index, and one map leads
from an owner and a name to a row.

Equal types are one row, so they compare as integers. The checker keeps its notes
on the tree in a table beside it, with room for five integers for each node.

The tree keeps numbers as source text. The dump prints a float's digits without
redundant zeros, which equals Rust's output up to 15 significant digits. Longer
floats would differ in the dump, and in the name of a missing pattern, but not in
the tree or in MIR, which has the exact bits.

After a Unicode update, regenerate `unicode.nc`:

```sh
NECROSIS_UPDATE_COMPILER_UNICODE=1 cargo test -p necrosis_syntax --test compiler_unicode
```
