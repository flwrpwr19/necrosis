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
toolchain_version=$("$work/package/necrosis" --version)
printf 'target=%s\nsource=%s\nversion=%s\n' "$target" "$source_sha" "$toolchain_version" > "$work/package/BUILD-INFO"
COPYFILE_DISABLE=1 tar -czf "$work/$archive" -C "$work/package" necrosis BUILD-INFO

tar -xzf "$work/$archive" -C "$work/smoke"
cat > "$work/smoke/smoke.nc" <<'EOF'
tissue Sample { reading: float, label: char, }
rite main() {
    vessel sample = Sample { reading: 2.5, label: 'N' };
    io::println(sample.reading * 2.0);
    io::println(sample.label);
}
EOF
actual=$("$work/smoke/necrosis" run "$work/smoke/smoke.nc" --release --target "$target")
expected=$(printf '5\nN')
if [ "$actual" != "$expected" ]; then
    printf 'Packaged compiler returned unexpected output: %s\n' "$actual" >&2
    exit 1
fi

mv "$work/$archive" "$output_dir/$archive"
printf '%s\n' "$output_dir/$archive"
