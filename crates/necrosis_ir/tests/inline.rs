//! What a release build does with calls of small rites.

use necrosis_ir::{optimize_wrapping, Program};

/// Gives an option of its number, or none.
const CHOOSE: &str = "rite 1 1 option 0:0:1
name choose
locals int option
temps int bool option option option
block
  at 0:0:1 load 0 0
  at 0:0:1 gt 1 %0 0
  branch %1 1 2
block
  at 0:0:1 call 2 option_some %0
  at 0:0:1 store 1 %2
  at 0:0:1 load 3 1
  return %3
block
  at 0:0:1 call 4 option_none
  return %4
end
";

fn optimized_with(callee: &str, main: &str) -> String {
    let mut program: Program = format!("mir 1\n{callee}{main}end\n").parse().unwrap();
    optimize_wrapping(&mut program);
    program.verify().unwrap();
    program.functions[1].to_string()
}

fn optimized(main: &str) -> String {
    optimized_with(CHOOSE, main)
}

#[test]
fn a_call_becomes_the_blocks_of_a_small_rite() {
    let main = optimized(
        "rite 0 0 void 0:0:1
name main
locals
temps option bool
block
  at 0:0:1 call 0 @1 7
  at 0:0:1 call 1 option_is_some %0
  at 0:0:1 call _ println %1
  return
",
    );
    assert!(!main.contains(" @1 "), "{main}");
    // On both ways, the option of the rite's local and then the result.
    assert_eq!(main.matches(" release ").count(), 3, "{main}");
}

#[test]
fn an_option_that_is_used_after_the_call_is_released_after_its_last_use() {
    let main = optimized(
        "rite 0 0 void 0:0:1
name main
locals
temps option option bool bool
block
  at 0:0:1 call 0 option_some 1
  at 0:0:1 call 1 @1 7
  at 0:0:1 call 2 option_is_some %0
  at 0:0:1 call 3 option_is_some %1
  at 0:0:1 call _ println %2
  at 0:0:1 call _ println %3
  return
",
    );
    assert!(!main.contains(" @1 "), "{main}");
    let temporary = "call 0 option_some 1\n  at 0:0:1 store 0 %0\n";
    assert!(main.contains(temporary), "{main}");
    assert!(main.contains(" release 0\n"), "{main}");
}

/// Its caller would clear and release the text on every call, even if it never gets here.
#[test]
fn a_call_that_would_leave_a_text_in_its_caller_stays() {
    let seldom = "rite 0 1 int 0:0:1
name main
locals int
temps int bool str
block
  at 0:0:1 load 0 0
  at 0:0:1 lt 1 %0 0
  branch %1 1 2
block
  at 0:0:1 string 2 -61
  CALL
  return 1
block
  return 0
";
    let gives = "rite 1 1 str 0:0:1
name label
locals int
temps int bool str str
block
  at 0:0:1 load 0 0
  at 0:0:1 gt 1 %0 0
  branch %1 1 2
block
  at 0:0:1 call 2 display 1
  return %2
block
  at 0:0:1 call 3 display 2
  return %3
end
";
    let takes = "rite 1 1 void 0:0:1
name show
locals str
temps str
block
  at 0:0:1 load 0 0
  at 0:0:1 call _ println %0
  return
end
";
    let call = "at 0:0:1 call 3 @1 7\n  at 0:0:1 call _ println %3";
    let main = seldom
        .replace("bool str", "bool str str")
        .replace("CALL", call);
    let main = optimized_with(gives, &main);
    assert!(main.contains(" @1 "), "{main}");
    let main = seldom.replace("CALL", "at 0:0:1 call _ @1 %2");
    let main = optimized_with(takes, &main);
    assert!(main.contains(" @1 "), "{main}");
}

#[test]
fn a_call_with_a_text_around_it_stays() {
    let main = optimized(
        "rite 0 0 void 0:0:1
name main
locals
temps str option bool
block
  at 0:0:1 call 0 display 1
  at 0:0:1 call 1 @1 7
  at 0:0:1 call 2 option_is_some %1
  at 0:0:1 call _ println %2
  at 0:0:1 call _ println %0
  return
",
    );
    assert!(main.contains(" @1 "), "{main}");
}

/// The last call has to stay for its text, and then the option from the first is an argument.
#[test]
fn a_call_stays_if_a_call_that_stays_takes_its_option() {
    let main = optimized(
        "rite 0 0 void 0:0:1
name main
locals
temps option str
block
  at 0:0:1 call 0 @1 7
  at 0:0:1 call 1 display 1
  at 0:0:1 call _ @2 %0 1
  at 0:0:1 call _ println %1
  return
end
rite 2 2 void 0:0:1
name show
locals option int
temps option bool
block
  at 0:0:1 load 0 0
  at 0:0:1 call 1 option_is_some %0
  at 0:0:1 call _ println %1
  return
",
    );
    assert!(main.contains(" @1 7\n"), "{main}");
    assert!(main.contains(" @2 %0 1\n"), "{main}");
}

#[test]
fn a_call_stays_if_its_option_goes_into_an_object() {
    let main = optimized(
        "rite 0 0 void 0:0:1
name main
locals
temps option option_vec
block
  at 0:0:1 call 0 @1 7
  at 0:0:1 call 1 typed_vec_new
  at 0:0:1 call _ typed_vec_push %1 %0
  return
",
    );
    assert!(main.contains(" @1 "), "{main}");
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
    let temporaries = " option".repeat(600);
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
