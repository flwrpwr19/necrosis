# Necrosis

Necrosis is an experimental programming language for native desktop
applications and websites. It combines a systems-language core for
application logic with built-in declarative UI, reactive state, and design
tokens.

The Rust toolchain scaffolds projects and checks syntax, names, types, and
ownership for supported parts of the language.

## Run a program

```sh
cargo build -p necrosis_driver
./target/debug/necrosis run crates/necrosis_syntax/tests/cases/positive/fib.nc
```

Pass a file to check it on its own, or pass a directory to include its
tomes and resolve imports between them. In a project directory, `src/util/math.nc`
is available as `util::math`. The checker reports when some type or ownership
analysis is deferred. Use `check --syntax-only` to run the parser alone.

`build` and `run` require complete semantic checking. On macOS ARM64
and Linux x64, `build` uses Cranelift and a system C compiler to create
an executable under `target/debug`. `run` builds it and returns its exit
status. Native support is still in development.

To inspect the intermediate representation, set `NECROSIS_DUMP_MIR=1` when running
`necrosis build <path>`. The driver writes `target/mir.dot` under the
project directory, or beside a single source file.

Run `necrosis test` to execute `culture` blocks in the project and its
`tests/` directory. Use `necrosis test --lib` for cultures in the application
tomes.

The compiler bundles standard tomes for console and file I/O, formatting,
collections, strings, `Option`, `Result`, and `Iterator`. See the
[standard library reference](necrosis-spec-v0.3.md#8-standard-library-std)
for supported operations.

## Develop

```sh
./scripts/ci.sh
./demo/phase0.sh
./demo/phase1.sh
./demo/phase2.sh
./demo/phase3.sh
cargo bench --locked -p necrosis_check --bench check
```

- [Language specification](necrosis-spec-v0.3.md)
- [Roadmap](necrosis-plan-v0.1.md)
- [Maintainer notes](docs/maintainer-notes.md)
- [Phase 1 check benchmark](docs/perf/phase1.md)
