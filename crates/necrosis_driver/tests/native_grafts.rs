#![cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64")
))]

use std::fs;
use std::process::Command;

fn golden(source: &str, expected: &str) {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("main.nc"), source).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .current_dir(dir.path())
        .args(["run", "main.nc", "--no-color"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{source}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, expected.as_bytes(), "{source}");
    assert!(output.stderr.is_empty(), "{output:?}");
}

#[test]
fn inherent_and_graft_methods_execute_natively() {
    golden(
        "graft Readable { rite read(&self) -> int; }
         tissue Counter { n: int, }
         impl Readable for Counter { rite read(&self) -> int { return self.n; } }
         impl Counter { rite offset(self, by: int) -> int { return self.n + by; } }
         rite main() {
             vessel counter = Counter { n: 41 };
             io::println(counter.read());
             io::println(counter.offset(1));
         }",
        "41\n42\n",
    );
}

#[test]
fn mutable_receiver_updates_record_without_changing_its_copy() {
    golden(
        "tissue Counter { n: int, }
         derive Copy for Counter;
         impl Counter {
             rite add(&mut self, by: int) { self.n = self.n + by; }
             rite read(&self) -> int { return self.n; }
         }
         rite main() {
             vessel mut counter = Counter { n: 40 };
             vessel original = counter;
             counter.add(2);
             io::println(counter.read());
             io::println(original.read());
         }",
        "42\n40\n",
    );
}

#[test]
fn iterator_for_loop_consumes_items_and_honors_continue() {
    golden(
        "graft Iterator { tissue Item; rite next(&mut self) -> Option[Item]; }
         tissue Counter { n: int, }
         impl Iterator for Counter {
             tissue Item = int;
             rite next(&mut self) -> Option[Item] {
                 if self.n >= 4 { return None; }
                 self.n = self.n + 1;
                 return Some(self.n);
             }
         }
         rite main() {
             for value in (Counter { n: 0, }) {
                 if value == 2 { continue; }
                 if value == 4 { break; }
                 io::println(value);
             }
         }",
        "1\n3\n",
    );
}

#[test]
fn generic_graft_dispatch_specializes_different_witnesses() {
    golden(
        "graft Readable { rite read(&self) -> int; }
         tissue First { n: int, }
         tissue Second { n: int, }
         impl Readable for First { rite read(&self) -> int { return self.n; } }
         impl Readable for Second { rite read(&self) -> int { return self.n + 1; } }
         rite get[T: Readable](counter: &T) -> int { return counter.read(); }
         rite main() {
             vessel first = First { n: 41 };
             vessel second = Second { n: 41 };
             io::println(get(&first));
             io::println(get(&second));
         }",
        "41\n42\n",
    );
}

#[test]
fn bundled_iterators_map_filter_and_iterate_a_custom_tissue() {
    golden(
        "graft std::iter::Iterator;
         graft std::iter;
         tissue Count { n: int, }
         impl Iterator for Count {
             tissue Item = int;
             rite next(&mut self) -> Option[Item] {
                 if self.n == 3 { return None; }
                 self.n = self.n + 1;
                 return Some(self.n);
             }
         }
         rite double(value: int) -> int { return value * 2; }
         rite odd(value: &int) -> bool { return *value % 2 != 0; }
         rite main() {
             for value in iter::map(Count { n: 0 }, double) { io::println(value); }
             for value in iter::filter(Count { n: 0 }, odd) { io::println(value); }
         }",
        "2\n4\n6\n1\n3\n",
    );
}
