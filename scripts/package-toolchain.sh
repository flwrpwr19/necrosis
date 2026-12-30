#!/bin/sh
# Package the built compilers and run a standalone program with the unpacked copy.
set -eu

if [ "$#" -ne 5 ]; then
    printf 'Usage: %s COMPILER TARGET SOURCE_SHA OUTPUT_DIRECTORY OWN_COMPILER\n' "$0" >&2
    exit 2
fi
compiler=$1
target=$2
source_sha=$3
own_compiler=$5
case "$target" in
    aarch64-apple-darwin|x86_64-unknown-linux-gnu) ;;
    *) printf 'Unsupported package target %s\n' "$target" >&2; exit 2 ;;
esac

mkdir -p "$4"
output_dir=$(cd "$4" && pwd)
work=$(mktemp -d "$output_dir/.toolchain.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM
archive="necrosis-$target.tar.gz"

mkdir "$work/package" "$work/smoke"
install -m 0755 "$compiler" "$work/package/necrosis"
install -m 0755 "$own_compiler" "$work/package/necrosis-own"
toolchain_version=$("$work/package/necrosis" --version)
printf 'target=%s\nsource=%s\nversion=%s\n' "$target" "$source_sha" "$toolchain_version" > "$work/package/BUILD-INFO"
COPYFILE_DISABLE=1 tar -czf "$work/$archive" -C "$work/package" necrosis necrosis-own BUILD-INFO

tar -xzf "$work/$archive" -C "$work/smoke"
cat > "$work/smoke/smoke.nc" <<'EOF'
tissue Sample { reading: float, label: char, }
rite main() {
    vessel sample = Sample { reading: 2.5, label: 'N' };
    io::println(sample.reading * 2.0);
    io::println(sample.label);
}
EOF
# Only what is in the archive takes part, and the cache of the user stays as it is.
unset NECROSIS_OWN_COMPILER
NECROSIS_CACHE_DIR="$work/cache"
export NECROSIS_CACHE_DIR
expected=$(printf '5\nN')
for backend in cranelift own; do
    path=$PATH
    # On macOS, our own backend needs no other program, so it finds none in this folder
    # that does not exist. With `CC` it would let that one link.
    if [ "$backend-$target" = own-aarch64-apple-darwin ]; then
        path=$work/nothing
        unset CC
    fi
    actual=$(PATH=$path "$work/smoke/necrosis" run "$work/smoke/smoke.nc" --release --target "$target" --backend "$backend")
    if [ "$actual" != "$expected" ]; then
        printf 'Packaged compiler returned unexpected output with --backend %s: %s\n' "$backend" "$actual" >&2
        exit 1
    fi
done

mv "$work/$archive" "$output_dir/$archive"
printf '%s\n' "$output_dir/$archive"
