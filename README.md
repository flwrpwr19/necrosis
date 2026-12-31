<p align="center">
  <img src="docs/assets/necrosis-pixel-banner.png" alt="Necrosis in pixel lettering beside a one-eyed specimen in a glowing tank" width="100%">
</p>

<p align="center">
  <img src="docs/assets/logo/mark.svg" alt="Necrosis logo: a purple one-eyed creature, decaying on its right side" width="96" height="96">
</p>

<h1 align="center">Necrosis</h1>

<p align="center">
  <b>A systems language for desktop apps and websites.</b><br>
  Ownership is checked when you build. Hello World is 34 kB and starts in about 2 ms.
</p>

<p align="center">
  <a href="https://github.com/flwrpwr19/necrosis/actions/workflows/ci.yml"><img src="https://github.com/flwrpwr19/necrosis/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status"></a>
  <img src="https://img.shields.io/badge/release-v0.2.0--web-d5ef72?labelColor=191520" alt="Latest release: v0.2.0-web">
  <img src="https://img.shields.io/badge/status-experimental-be9dd6?labelColor=191520" alt="Status: experimental">
</p>

<p align="center">
  <a href="docs/usage.md">Guide</a> ·
  <a href="necrosis-spec-v0.3.md">Specification</a> ·
  <a href="necrosis-plan-v0.1.md">Roadmap</a> ·
  <a href="showcase">Showcase</a>
</p>

## Code

```rust
graft std::ui;

tissue Counter {
    count: pulse[int],
}

surface CounterView(model: Counter) {
    Column(spacing: token.space.md) {
        Text("Count: {model.count}") style type.heading
        Button("Increment", on_press: rite() { model.count = model.count + 1 })
    }
}

rite main() {
    ui::show(CounterView(Counter { count: pulse(0) }));
}
```

## Benchmarks

<img src="docs/assets/benchmarks.svg" alt="Bar chart of Necrosis beside C, Rust, Swift and Go. Fibonacci of 40: Necrosis 147 ms, with its own backend 124 ms, C 147, Rust 148, Swift 238, Go 226. Hello World, start and exit: 2.4 and 2.1 ms, C 2.0, Rust 2.2, Swift 2.0, Go 2.6. Hello World size: 34 and 34 kB, C 33, Rust 330, Swift 50, Go 1,658." width="100%">

<p align="center"><sub>Shorter is better. Start and size are for Hello World. Medians on an Apple M5 Pro. Necrosis uses LLVM; its own backend is written in Necrosis.<br>
<a href="docs/perf/readme-benchmark.json">Figures</a> · <a href="scripts/readme-benchmark.py">Script</a></sub></p>

| Web | Measured | Goal |
| :-- | --: | --: |
| Motion demo, whole page | **6.9 kB** gzipped | – |
| Live stylesheet reload | **23.5 ms** worst of 8 | 100 ms |
| Animation in Chromium | **91–100 fps** | 120 fps |

<p align="center"><sub><a href="docs/perf/phase4.md">Web measurements</a> · <a href="docs/perf/phase7.md">Backends</a> · <a href="necrosis-plan-v0.1.md#global-constraints">All goals</a></sub></p>

## Try it

```sh
cargo build --locked -p necrosis_driver
./target/debug/necrosis preview --web demo/phase4-anatomy.nc
```

<sub>Needs Rust 1.75. Native UI is still being tested on hardware.</sub>
