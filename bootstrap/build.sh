#!/bin/sh
# Rebuild the compiler in Necrosis from the committed C seeds, with only a C
# compiler, and check that the result reproduces itself.
set -eu

if [ "$#" -ne 1 ]; then
    printf 'Usage: %s OUTPUT_DIRECTORY\n' "$0" >&2
    exit 2
fi

bootstrap=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd -P)
repo=$(dirname -- "$bootstrap")
out=$1
mkdir -p -- "$out"
out=$(CDPATH='' cd -- "$out" && pwd -P)
work=$(mktemp -d "$out/.bootstrap.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
trap 'exit 1' HUP INT TERM

export LC_ALL=C
# Manifests separate their fields with spaces, so they hold relative paths.
cd -- "$repo"

# project NAME TOME... writes the manifest of a project and the standard library.
# Its anatomy tome holds surfaces, which the compiler in Necrosis refuses.
project() {
    printf 'project %s\n' "$1"
    shift
    for tome; do
        printf 'tome %s %s\n' "$(basename -- "$tome" .nc)" "$tome"
    done
    for tome in crates/necrosis_driver/stdlib/*.nc; do
        [ "$tome" != crates/necrosis_driver/stdlib/anatomy.nc ] || continue
        printf 'std %s %s\n' "$(basename -- "$tome" .nc)" "$tome"
    done
}

# compile STAGE turns the C of a stage into its two programs.
compile() {
    "${CC:-cc}" -std=c11 -O2 -Werror "$1/necrosis.c" -lm -o "$1/necrosis"
    "${CC:-cc}" -std=c11 -O2 -Werror -I "$bootstrap/src" "$1/mir-reader.c" \
        "$bootstrap/src/stream.c" -lm -o "$1/mir-reader"
}

# translate STAGE MANIFEST OUTPUT writes a project as C with the programs of a stage.
translate() {
    "$1/necrosis" mir "$2" > "$work/mir"
    if [ "$(sed -n 2p "$work/mir")" != 'mir 1' ]; then
        {
            sed 1d "$work/mir"
            "$1/necrosis" types "$2"
            "$1/necrosis" ownership "$2"
        } | grep -E '^(E|refused)' >&2 || printf 'No MIR for %s\n' "$2" >&2
        return 1
    fi
    sed 1d "$work/mir" | NECROSIS_BOOTSTRAP_EMIT_C=1 "$1/mir-reader" > "$3"
}

project compiler compiler/src/*.nc > "$work/compiler"
project mir_reader bootstrap/src/*.nc > "$work/reader"

# The seed may be older than the source, so its C can differ from the next. A
# stage whose C equals the C it was built from is a compiler that rebuilds itself.
stage=0
mkdir "$work/0"
cp "$bootstrap/seed/necrosis.c" "$bootstrap/seed/mir-reader.c" "$work/0"
while :; do
    here=$work/$stage
    compile "$here"
    stage=$((stage + 1))
    next=$work/$stage
    mkdir "$next"
    translate "$here" "$work/compiler" "$next/necrosis.c"
    translate "$here" "$work/reader" "$next/mir-reader.c"
    if cmp -s "$here/necrosis.c" "$next/necrosis.c" &&
        cmp -s "$here/mir-reader.c" "$next/mir-reader.c"; then
        break
    fi
    if [ "$stage" -eq 3 ]; then
        printf '%s\n' 'The rebuilt compiler does not reproduce itself.' >&2
        exit 1
    fi
done

project fib crates/necrosis_syntax/tests/cases/positive/fib.nc |
    sed 's/^tome fib /tome main /' > "$work/fib"
translate "$here" "$work/fib" "$work/fib.c"
"${CC:-cc}" -std=c11 -O2 -Werror "$work/fib.c" -lm -o "$work/fib.out"
"$work/fib.out" > "$work/fib.actual"
printf '%s\n' 0 1 1 2 3 5 8 13 21 34 > "$work/fib.expected"
cmp "$work/fib.expected" "$work/fib.actual"

# Bad source must fail with its lesion and without any C.
printf '%s\n' 'rite main() { return missing(); }' > "$work/invalid.nc"
(
    cd -- "$work"
    printf '%s\n' 'project invalid' 'tome main invalid.nc' > invalid
    if translate "$here" invalid invalid.c 2> invalid.stderr; then
        printf '%s\n' 'The rebuilt compiler accepted invalid source.' >&2
        exit 1
    fi
    test ! -e invalid.c
    grep -q 'unresolved name `missing`' invalid.stderr
)

for file in necrosis mir-reader necrosis.c mir-reader.c; do
    mv -f -- "$here/$file" "$out/$file"
done
printf 'Built %s/necrosis and %s/mir-reader. They reproduce themselves.\n' "$out" "$out"
