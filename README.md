# Necrosis

Necrosis is a systems language with a declarative UI model. The Phase 0
Rust toolchain scaffolds a project, parses `.nc` source, and renders syntax
diagnostics.

## Try the syntax checker

```sh
cargo build -p necrosis_driver
./target/debug/necrosis new hello
./target/debug/necrosis check hello
```

`check` accepts a source file or a directory. `build` and `run` currently
perform syntax checks. Code generation and execution are planned for Phase 3.

## Develop

```sh
./scripts/ci.sh
./demo/phase0.sh
```

- [Language specification](necrosis-spec-v0.3.md)
- [Roadmap](necrosis-plan-v0.1.md)
- [Maintainer notes](docs/maintainer-notes.md)
