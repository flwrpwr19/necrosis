#!/bin/sh
set -eu

repo=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT

cd "$repo"
mkdir -p "$work/project/src/util"

cat > "$work/project/src/util/math.nc" <<'SOURCE'
expose rite next(value: int) -> int {
    return value + 1;
}
SOURCE

cat > "$work/project/src/main.nc" <<'SOURCE'
graft util::math::next as advance;

rite main() -> int {
    vessel base = 41;
    return advance(base);
}
SOURCE

awk 'BEGIN {
    for (i = 0; i < 73; i++)
        printf "rite sample%d(x: int) -> int {\n    vessel value = x + 1;\n    return value;\n}\n", i
}' > "$work/project/src/examples.nc"

run_check() {
    cargo run --quiet --locked -p necrosis_driver -- --no-color check "$work/project"
}

echo '$ necrosis check .'
run_check > "$work/clean.log" 2>&1
cat "$work/clean.log"
grep -qx '0 lesions, 3 tomes' "$work/clean.log"
if grep -q 'semantic check incomplete' "$work/clean.log"; then
    echo "clean demo unexpectedly deferred semantic checking" >&2
    exit 1
fi

expect_error() {
    label=$1
    code=$2
    cat > "$work/project/src/failure.nc"
    echo "\$ necrosis check .  # $label"

    status=0
    run_check > "$work/error.log" 2>&1 || status=$?
    cat "$work/error.log"
    if [ "$status" -ne 1 ] || ! grep -q "ERROR .* $code]" "$work/error.log"; then
        echo "expected $code and exit 1, got $status" >&2
        exit 1
    fi
    if [ "$code" = E301 ]; then
        grep -q 'reckoning:' "$work/error.log"
    fi
}

expect_error 'unknown name' E101 <<'SOURCE'
rite fail() {
    missing();
}
SOURCE

expect_error 'wrong type' E201 <<'SOURCE'
rite fail() -> int {
    return false;
}
SOURCE

expect_error 'moved vessel' E301 <<'SOURCE'
rite consume(value: ~str) {}

rite fail() {
    vessel payload = ~"hello";
    consume(payload);
    consume(payload);
}
SOURCE
