#!/bin/sh
set -eu

repo=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT

cd "$repo"
mkdir -p "$work/project/src"

cat > "$work/project/src/main.nc" <<'SOURCE'
graft std::collections::Map;
graft std::collections::Vec;
graft std::io;

graft Drawable { rite draw(&self) -> int; }
tissue Point { x: int, y: int, }
impl Drawable for Point {
    rite draw(&self) -> int { return self.x + self.y; }
}
rite render[T: Drawable](point: &T) -> int { return point.draw(); }

rite main() {
    vessel p = Point { x: 1, y: 2 };
    io::println(render(&p));

    vessel mut nums: Vec[int] = Vec::new();
    nums.push(1);
    nums.push(2);
    nums.push(3);
    for n in &nums { io::println(n); }
    io::println(nums.get(0));
    io::println(nums.pop());

    vessel mut scores: Map[str, int] = Map::new();
    scores.insert("alice", 100);
    scores.insert("bob", 85);
    match scores.get("alice") {
        Some(score) => io::println(score),
        None => io::println("not found"),
    }
}
SOURCE

run_check() {
    cargo run --quiet --locked -p necrosis_driver -- --no-color check "$work/project"
}

echo '$ necrosis check .'
status=0
run_check > "$work/clean.log" 2>&1 || status=$?
cat "$work/clean.log"
test "$status" -eq 0
grep -qx '0 lesions, 1 tome' "$work/clean.log"
if grep -q 'semantic check incomplete' "$work/clean.log"; then
    echo "clean demo unexpectedly deferred semantic checking" >&2
    exit 1
fi

cat > "$work/project/src/non_exhaustive.nc" <<'SOURCE'
tissue Step { A, B, C, D, E, F, G, H, I, J, K, L, }

rite score(result: Result[Step, str]) -> int {
    return match result {
        Ok(Step::A) => 1, Ok(Step::B) => 2, Ok(Step::C) => 3,
        Ok(Step::D) => 4, Ok(Step::E) => 5, Ok(Step::F) => 6,
        Ok(Step::G) => 7, Ok(Step::H) => 8, Ok(Step::I) => 9,
        Ok(Step::J) => 10, Ok(Step::K) => 11, Ok(Step::L) => 12,
    };
}
SOURCE

echo '$ necrosis check .  # omitted error variant'
status=0
run_check > "$work/error.log" 2>&1 || status=$?
cat "$work/error.log"
test "$status" -eq 1
grep -q 'ERROR .* E401]' "$work/error.log"
grep -Fq 'match not exhaustive: missing `Err(str)`' "$work/error.log"
