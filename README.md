# Necrosis

Necrosis is an experimental programming language for native desktop
applications and websites. It combines a systems-language core for
application logic with built-in declarative UI, reactive state, and design
tokens.

The Rust toolchain scaffolds projects and checks syntax, names, types, and
ownership for supported parts of the language.

## Try the checker

```sh
cargo build -p necrosis_driver
./target/debug/necrosis new hello
./target/debug/necrosis check hello
```

Pass a file to check it on its own, or pass a directory to include its
tomes and resolve imports between them. In a project directory, `src/util/math.nc`
is available as `util::math`. The checker reports when some type or ownership
analysis is deferred. Use `check --syntax-only` to run the parser alone.

`build` and `run` currently perform syntax checks. Code generation and
execution are planned for Phase 3.

## Develop

```sh
./scripts/ci.sh
./demo/phase0.sh
./demo/phase1.sh
./demo/phase2.sh
cargo bench --locked -p necrosis_check --bench check
```

- [Language specification](necrosis-spec-v0.3.md)
- [Roadmap](necrosis-plan-v0.1.md)
- [Maintainer notes](docs/maintainer-notes.md)
- [Phase 1 check benchmark](docs/perf/phase1.md)
