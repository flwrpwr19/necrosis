#!/bin/sh
set -eu

repo=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT

cd "$repo"
echo '$ necrosis new phase0'
cargo run --quiet -p necrosis_driver --bin necrosis -- new "$work/phase0"

echo '$ necrosis check --syntax-only phase0'
cargo run --quiet -p necrosis_driver --bin necrosis -- check --syntax-only "$work/phase0"

cat > "$work/broken.nc" <<'SOURCE'
rite main() {
    vessel count: int = ;
}
SOURCE

echo '$ necrosis check --syntax-only broken.nc'
status=0
cargo run --quiet -p necrosis_driver --bin necrosis -- --no-color check --syntax-only "$work/broken.nc" || status=$?
if [ "$status" -ne 1 ]; then
    echo "expected a syntax lesion and exit 1, got $status" >&2
    exit 1
fi
