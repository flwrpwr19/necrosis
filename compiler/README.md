# The compiler in Necrosis

This project will replace the Rust front end. It holds the lexer and
the parser today, and the Rust compiler builds it. [`bootstrap/`](../bootstrap/README.md) stays separate
until this compiler can compile itself.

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

## Comparing with Rust

```sh
python3 scripts/compiler-parity.py
```

The script runs both compilers over the repository's `.nc` files, the native
goldens, the documentation examples, generated malformed text, damaged copies of
real programs, random syntax, both sides of every nesting and chain limit, and
both sides of every Unicode range edge. It prints the matches per stage and
fails if any program differs, or if no program reaches some node kind or parser
lesion. CI runs it. Pass `--compiler` to test another build, such as one made
through the bootstrap's C backend.

## Layout

| Tome | Contents |
| --- | --- |
| `dump.nc` | Tokens, trees and lesions as text |
| `kind.nc` | Token kinds as integers, in the order of Rust's `TokenKind` |
| `lexer.nc` | Source text to token and lesion tables |
| `lesion.nc` | The wording of each lesion |
| `literal.nc` | The values of literal tokens |
| `parser.nc` | Tokens to a syntax tree |
| `tree.nc` | Node kinds and the layout of the tree |
| `unicode.nc` | Generated identifier and whitespace ranges |

Tokens are parallel integer vectors of kinds, starts and ends. Text stays in the
source until something needs it. Lesions are stored the same way.

The tree is one integer vector. A node is its kind, first and last token, detail
token, child count and children, and other nodes refer to it by its index. The
parser's cursor and its lesions live in the same vector, so each rite passes one
table.

The tree keeps numbers as source text. The dump prints a float's digits without
redundant zeros, which equals Rust's output up to 15 significant digits. Longer
floats would differ in the dump, not in the tree.

After a Unicode update, regenerate `unicode.nc`:

```sh
NECROSIS_UPDATE_COMPILER_UNICODE=1 cargo test -p necrosis_syntax --test compiler_unicode
```
