//! What a release build does with calls of small rites.

use necrosis_ir::{optimize_wrapping, Program};

const CHOOSE: &str = "rite 1 1 str 0:0:1
name choose
locals int str
temps int bool str str str
block
  at 0:0:1 load 0 0
  at 0:0:1 gt 1 %0 0
  branch %1 1 2
block
  at 0:0:1 call 2 display %0
  at 0:0:1 store 1 %2
  at 0:0:1 load 3 1
  return %3
block
  at 0:0:1 call 4 display 0
  return %4
end
";

fn optimized(main: &str) -> String {
    let mut program: Program = format!("mir 1\n{CHOOSE}{main}end\n").parse().unwrap();
    optimize_wrapping(&mut program);
    program.verify().unwrap();
    program.functions[1].to_string()
}

#[test]
fn a_call_becomes_the_blocks_of_a_small_rite() {
    let main = optimized(
        "rite 0 0 void 0:0:1
name main
locals
temps str
block
  at 0:0:1 call 0 @1 7
  at 0:0:1 call _ println %0
  return
",
    );
    assert!(!main.contains(" @1 "), "{main}");
    // On both ways, the text of the rite's local and then the result.
    assert_eq!(main.matches(" release ").count(), 3, "{main}");
}

#[test]
fn a_text_that_is_used_after_the_call_is_released_after_its_last_use() {
    let main = optimized(
        "rite 0 0 void 0:0:1
name main
locals
temps str str str
block
  at 0:0:1 call 0 display 1
  at 0:0:1 call 1 @1 7
  at 0:0:1 call 2 str_concat %0 %1
  at 0:0:1 call _ println %2
  return
",
    );
    let temporary = "call 0 display 1\n  at 0:0:1 store 0 %0\n";
    assert!(main.contains(temporary), "{main}");
    assert!(main.contains(" release 0\n"), "{main}");
}

#[test]
fn only_small_rites_that_can_return_are_inlined() {
    let call = "rite 0 0 void 0:0:1
name main
locals
temps
block
  at 0:0:1 call _ @1
  return
";
    let kept = |callee: &str| {
        let mut program: Program = format!("mir 1\n{callee}end\n{call}end\n").parse().unwrap();
        optimize_wrapping(&mut program);
        program.verify().unwrap();
        program.functions[1].to_string().contains(" @1")
    };
    let prints = |count: usize| {
        format!(
            "rite 1 0 void 0:0:1\nname other\nlocals\ntemps\nblock\n{}  return\n",
            "  at 0:0:1 call _ println 1\n".repeat(count)
        )
    };
    assert!(!kept(&prints(24)));
    assert!(kept(&prints(25)));
    assert!(kept(
        "rite 1 0 void 0:0:1\nname other\nlocals\ntemps str\nblock\n  at 0:0:1 string 0 -61\n  panic %0\n"
    ));
}

#[test]
fn a_rite_with_2000_instructions_gets_no_more() {
    let calls = (0..600)
        .map(|out| format!("  at 0:0:1 call {out} @1 7\n"))
        .collect::<Vec<_>>()
        .concat();
    let temporaries = " str".repeat(600);
    let main = optimized(&format!(
        "rite 0 0 void 0:0:1\nname main\nlocals\ntemps{temporaries}\nblock\n{calls}  return\n"
    ));
    let instructions = main
        .lines()
        .filter(|line| line.starts_with("  at "))
        .count();
    assert!((2000..2030).contains(&instructions), "{instructions}");
    assert!(main.contains(" @1 7\n"));
}
