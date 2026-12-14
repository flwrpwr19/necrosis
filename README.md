<img src="docs/assets/necrosis-pixel-banner.png" alt="Necrosis in pixel lettering alongside a single-eyed specimen" width="100%">

# Necrosis

An experimental systems language for desktop applications and websites, with checked ownership, reactive UI, and a static web backend.

[Guide](docs/usage.md) · [Specification](necrosis-spec-v0.3.md) · [Roadmap](necrosis-plan-v0.1.md) · [Counter example](crates/necrosis_syntax/tests/cases/positive/counter.nc)

```sh
cargo build --locked -p necrosis_driver
./target/debug/necrosis preview --web demo/phase4-anatomy.nc
```

**Latest release** `v0.2.0-web` · Native UI is undergoing hardware validation. On `main`, the CLI also formats projects, generates HTML documentation, and resolves Git dependencies.

## Performance

| Status | Workload | Result or target |
| --- | --- | --- |
| Measured | Web motion demo on an Apple M5 Pro | 6.9 kB gzipped for the full page, 91–100 presented frames/s in Chromium |
| Measured | Live stylesheet reload on the same machine | 23.5 ms worst case across eight edits |
| Target | Native UI on an integrated GPU | 120 fps sustained, under 8 ms p95 input-to-pixels, under 16 ms cold window startup |
| Stretch target | Self-hosted compiler on the largest reference build | Half the peak RAM of Cargo and `rustc` on the matched workload |

[Web benchmarks](docs/perf/phase4.md) · [Native backend comparison](docs/perf/phase7.md) · [Performance gates](necrosis-plan-v0.1.md#global-constraints)
