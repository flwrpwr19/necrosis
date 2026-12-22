#!/bin/sh
# Rebuild the native bootstrap and check the committed C seed against its source.
set -eu

if [ "$#" -ne 1 ]; then
    printf 'Usage: %s OUTPUT_DIRECTORY\n' "$0" >&2
    exit 2
fi

bootstrap=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd -P)
repo=$(dirname -- "$bootstrap")
out=$1
mkdir -p -- "$out"
work=$(mktemp -d "$out/.bootstrap.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
trap 'exit 1' HUP INT TERM

export LC_ALL=C
export NECROSIS_BOOTSTRAP_MODULE_DIR="$bootstrap/src"
export NECROSIS_BOOTSTRAP_SOURCE=1
export NECROSIS_BOOTSTRAP_EMIT_C=1
export NECROSIS_BOOTSTRAP_EMIT_MIR=0

compile_reader() {
    "${CC:-cc}" -std=c11 -O2 -Werror "$1" \
        "$bootstrap/src/stream.c" "$bootstrap/src/source.c" -lm -o "$2"
}

compile_reader "$bootstrap/seed/mir-reader.c" "$work/stage0"
"$work/stage0" < "$bootstrap/src/main.nc" > "$work/stage1.c"
if ! cmp -s "$bootstrap/seed/mir-reader.c" "$work/stage1.c"; then
    printf '%s\n' 'The committed C seed differs from the current Necrosis source output.' >&2
    exit 1
fi

compile_reader "$work/stage1.c" "$work/stage1"
"$work/stage1" < "$bootstrap/src/main.nc" > "$work/stage2.c"
cmp "$work/stage1.c" "$work/stage2.c"

compile_reader "$work/stage2.c" "$work/stage2"
"$work/stage2" < "$bootstrap/src/main.nc" > "$work/stage3.c"
cmp "$work/stage2.c" "$work/stage3.c"

"$work/stage2" < "$repo/crates/necrosis_syntax/tests/cases/positive/fib.nc" > "$work/fib.c"
"${CC:-cc}" -std=c11 -O2 -Werror "$work/fib.c" -lm -o "$work/fib"
"$work/fib" > "$work/fib.actual"
printf '%s\n' 0 1 1 2 3 5 8 13 21 34 > "$work/fib.expected"
cmp "$work/fib.expected" "$work/fib.actual"

# Bad source must fail before exposing any C output.
if printf '%s\n' 'rite main() { return missing(); }' |
    "$work/stage2" > "$work/invalid.c" 2> "$work/invalid.stderr"; then
    printf '%s\n' 'The rebuilt compiler accepted invalid source.' >&2
    exit 1
fi
test ! -s "$work/invalid.c"
grep -q 'unknown rite' "$work/invalid.stderr"

mv -f -- "$work/stage2" "$out/mir-reader"
printf 'Built and verified %s/mir-reader\n' "$out"
