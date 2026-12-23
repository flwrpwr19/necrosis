# The compiler in Necrosis

This project will replace the Rust front end. It holds the lexer today, and the
Rust compiler builds it. [`bootstrap/`](../bootstrap/README.md) stays separate
until this compiler can compile itself.

```sh
cargo build -p necrosis_driver
target/debug/necrosis build --release compiler
compiler/target/release/necrosis tokens showcase/src/main.nc
```

`tokens` writes each token as its kind, byte span and text, then each lesion.
`necrosis dump tokens` writes the same from the Rust compiler. It is hidden from
the help because only this comparison uses it.

## Comparing with Rust

```sh
python3 scripts/compiler-parity.py
```

The script runs both compilers over the repository's `.nc` files, the native
goldens, the documentation examples, generated malformed text, and both sides of
every Unicode range edge. It prints the matches per stage and fails if any
program differs. CI runs it. Pass `--compiler` to test another build, such as
one made through the bootstrap's C backend.

## Layout

| Tome | Contents |
| --- | --- |
| `kind.nc` | Token kinds as integers, in the order of Rust's `TokenKind` |
| `lexer.nc` | Source text to token and lesion tables |
| `lesion.nc` | The wording of each lesion |
| `unicode.nc` | Generated identifier and whitespace ranges |

Tokens are parallel integer vectors of kinds, starts and ends. Text stays in the
source until something needs it. Lesions are stored the same way.

After a Unicode update, regenerate `unicode.nc`:

```sh
NECROSIS_UPDATE_COMPILER_UNICODE=1 cargo test -p necrosis_syntax --test compiler_unicode
```
