# Necrosis website

Run these commands from `website/` with Node 22.12 or newer, the repository Rust toolchain, and a system C compiler. The build runs the book’s culture, compiles the interactive counter and specimen tray lessons, and generates the standard library reference.

```sh
npm ci
npm run dev
npm run build
npm run preview
```

Deploy the contents of `dist/` to a static host. Set `NECROSIS_SITE_BASE` before building if the host serves the site from a subpath.

The specification and roadmap use the Markdown sources at the repository root.

The homepage and quickstart display a runnable Necrosis program from `src/examples/hello.nc`. From the repository root, `cargo run --locked -p necrosis_driver -- run website/src/examples/hello.nc` prints its output.

## Homepage benchmarks

The published data comes from the `v0.1.0-first-pulse` compiler. Build that tag on a macOS ARM64 machine, then run this from the repository root.

```sh
python3 website/scripts/native-benchmark.py /path/to/necrosis --label 'Necrosis 0.1.0'
```

The command prints JSON in the format used by `src/lib/native-benchmark.json`. It measures one console program on one host. UI figures on the homepage are targets from the language specification.

## Image sources

The homepage, favicon, and repository banner use the Necrosis specimen mark. Its
transparent sprite is in `assets/necrosis-specimen.png`, and the containment
chamber is in `assets/containment-vault.webp`. The website uses stepped motion
for the sprite and follows the system's reduced-motion preference.

Pixelify Sans is the display face. Geist Mono is used for reading and code.
Their licenses are in `assets/pixelify-license.txt` and
`assets/geist-license.txt`.

The local asset archive contains resized copies of [TheadoreTwombly's photograph of the former Georgian SSR Ministry of Highway Construction](https://commons.wikimedia.org/wiki/File:Bank-of-georgia-headquarter.jpg) under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) and [Wellcome Collection's hand radiograph](https://commons.wikimedia.org/wiki/File:X-ray_photograph_of_the_hand._Wellcome_M0019298.jpg) under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
