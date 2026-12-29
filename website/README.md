# Necrosis website

Run these commands from `website/` with Node 22.12 or newer, the repository Rust toolchain, and a system C compiler. The build compiles the book, runs its samples, generates the standard library reference, and checks that the links in `dist/` resolve.

```sh
npm ci
npm run dev
npm run build
npm run preview
```

Pushes to `main` that change the site or its sources publish it to
https://flwrpwr19.github.io/necrosis/ through `.github/workflows/pages.yml`.

To host it elsewhere, deploy the contents of `dist/` to a static host. Set `NECROSIS_SITE_BASE` before building if the host serves the site from a subpath.

The specification and roadmap use the Markdown sources at the repository root.

The homepage and quickstart display a runnable Necrosis program from `src/examples/hello.nc`. From the repository root, `cargo run --locked -p necrosis_driver -- run website/src/examples/hello.nc` prints its output.

The ownership section shows `moved.nc` and `borrowed.nc` with their recorded compiler output. `moved.nc` is meant to fail with `E301`. The reactive section embeds the compiled counter that `prebuild` writes to `target/public/book/`. If a compiler change alters either program's output, update `src/components/Ownership.astro`.

## The book

`scripts/build-book.mjs` builds the book from `src/book/` and stops at the first problem.

- `contents.json` lists the parts and their chapters in reading order.
- `chapters/NAME.nc` is a surface called `Chapter`. The web backend compiles its text. It opens with a level 1 heading and a paragraph without backticks; after that, backticks mark code.
- `samples/` holds the programs that the chapters show. `necrosis fmt --check` covers them and the chapters.
- `samples/NAME.expected.json` says what a sample must do. The build compares it with what happens.
- `sessions.json` lists the commands of the terminal sessions. The build runs them in an empty folder. A step that must fail names its exit `status` and a part of its report in `says`.

A link such as `Link("values.nc", href: "#run-values")` puts a sample in its place. The word after `#` says what the build does with the file:

| Link | The build |
| --- | --- |
| `#run-` | runs the program, compares all its output (`stdout`), and shows it |
| `#fails-` | the same for a program that fails, with its `status` and `stderr` |
| `#refused-` | compiles a file from `samples/refused/` and expects the error in `lesion` |
| `#lint-` | runs `necrosis autopsy`, compares the codes in `warnings`, and shows the report |
| `#web-` | compiles the surface, checks it with `autopsy --strict`, and shows the live page |
| `#file-` | shows a file that a session or project uses |
| `#session-` | runs the commands and shows them with their output |
| `#commands-` | shows commands, and compares their names and options with `--help` |

The build also stops when a sample, an expectation, a session or a chapter is not used, when `library.nc` misses an item that the standard library exposes, and when a program that should fail starts to work. In the last case the compiler has improved: update the chapter.

`npm run build` ends with `scripts/check-links.mjs`, which looks up the links, files and anchors in `dist/`, also in frames, `srcset` lists and style sheets.

## Local animation lab

From `website/`, run `npm run dev:lab` and open
`http://127.0.0.1:4322/` to preview the Necrosis specimen's motion studies.
Choose a loop, scrub individual frames, or switch on the pixel grid.
The lab has its own Astro root and is outside the public site's route tree
and static build.

## Homepage benchmarks

The published data comes from a release compiler built at the commit recorded in `src/lib/native-benchmark.json`. The script needs a macOS ARM64 machine with Clang, Rust, Go, Swift, Python 3, and Node.js. Run it from the repository root.

```sh
python3 website/scripts/native-benchmark.py /path/to/necrosis --commit "$(git rev-parse --short HEAD)"
```

The command prints JSON in the format used by `src/lib/native-benchmark.json`. It builds the same console program in each language with release settings, then reports file size and median launch time. Python and Node.js have no executable size. If the results change, check the comparisons written in `src/components/Performance.astro`.

The press timer beside the live counter measures in the visitor's browser and stores nothing. UI targets on the homepage come from the language specification.

## Image sources

The header, footer, and favicon use the Necrosis logo, copied from
`docs/assets/logo/`: `mark-32.svg` as `assets/logo.svg`, `icon-16.svg` as
`assets/favicon.svg`, and `icon-32.png` as `assets/favicon-32.png`. The animated
specimen on the homepage is a separate transparent sprite,
`assets/necrosis-specimen.png`, and the containment
chamber is in `assets/containment-vault.webp`. `assets/tank.webp` is a crop of
the same chamber, used by the ownership section. The homepage draws both in one
WebGL 2 shader, `src/lib/vault-scene.ts`, which moves the light, liquid, cables,
and steam. The specimen watches the pointer and reacts when its tank is clicked.
The still artwork is shown when WebGL 2 is unavailable or the system asks for
reduced motion.

Pixelify Sans is the display face. Geist is used for reading, and Geist Mono for
code and measured values.
Their licenses are in `assets/pixelify-license.txt` and
`assets/geist-license.txt`.

The local asset archive contains resized copies of [TheadoreTwombly's photograph of the former Georgian SSR Ministry of Highway Construction](https://commons.wikimedia.org/wiki/File:Bank-of-georgia-headquarter.jpg) under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) and [Wellcome Collection's hand radiograph](https://commons.wikimedia.org/wiki/File:X-ray_photograph_of_the_hand._Wellcome_M0019298.jpg) under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
