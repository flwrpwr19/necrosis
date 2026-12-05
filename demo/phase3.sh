#!/bin/sh
set -eu

repo=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT

cd "$repo"
cargo build --quiet --locked -p necrosis_driver
compiler="$repo/target/debug/necrosis"
fixtures="$repo/crates/necrosis_syntax/tests/cases/positive"

cp "$fixtures/hello.nc" "$fixtures/fib.nc" "$fixtures/filter.nc" "$work/"
printf 'Hello, necrosis\n' > "$work/hello.out"
printf '%s\n' 0 1 1 2 3 5 8 13 21 34 > "$work/fib.out"
printf '%s\n' 2 4 6 8 10 > "$work/filter.out"
for sample in hello fib filter; do
    "$compiler" run "$work/$sample.nc" > "$work/stdout"
    diff -u "$work/$sample.out" "$work/stdout"
    cat "$work/stdout"
done

mkdir -p "$work/project/src" "$work/project/tests"
cat > "$work/project/src/math.nc" <<'SOURCE'
expose rite twice(n: int) -> int { return n * 2; }
culture doubles { assert_eq(twice(21), 42); }
SOURCE
cat > "$work/project/tests/calls.nc" <<'SOURCE'
graft math::twice;
culture imported_rite { assert_eq(twice(-3), -6); }
SOURCE
"$compiler" test "$work/project" > "$work/cultures"
grep -x 'culture: 2 passed, 0 lesions' "$work/cultures"
"$compiler" test --lib "$work/project" > "$work/cultures"
grep -x 'culture: 1 passed, 0 lesions' "$work/cultures"

cat > "$work/error.nc" <<'SOURCE'
rite main() -> Result[int, str] {
    return Err("division by zero");
}
SOURCE
status=0
"$compiler" run "$work/error.nc" > "$work/stdout" 2> "$work/stderr" || status=$?
test "$status" -eq 1
test ! -s "$work/stdout"
grep -x 'lesion: division by zero' "$work/stderr"
