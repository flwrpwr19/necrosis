#!/bin/sh
# Package a built compiler and run a standalone program with the unpacked copy.
set -eu

if [ "$#" -ne 4 ]; then
    printf 'Usage: %s COMPILER TARGET SOURCE_SHA OUTPUT_DIRECTORY\n' "$0" >&2
    exit 2
fi
compiler=$1
target=$2
source_sha=$3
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
printf 'target=%s\nsource=%s\n' "$target" "$source_sha" > "$work/package/BUILD-INFO"
COPYFILE_DISABLE=1 tar -czf "$work/$archive" -C "$work/package" necrosis BUILD-INFO

tar -xzf "$work/$archive" -C "$work/smoke"
printf 'rite main() { io::println("Necrosis toolchain"); }\n' > "$work/smoke/smoke.nc"
actual=$("$work/smoke/necrosis" run "$work/smoke/smoke.nc" --release --target "$target")
if [ "$actual" != "Necrosis toolchain" ]; then
    printf 'Packaged compiler returned unexpected output: %s\n' "$actual" >&2
    exit 1
fi

mv "$work/$archive" "$output_dir/$archive"
printf '%s\n' "$output_dir/$archive"
