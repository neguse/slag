//! Conditions that only the simplified program answers.

mod common;

use common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_passes::assertions::{Outcome, outcomes, remove};

/// The function that stands for the assertion comes first in every program here.
const ASKED: [FuncId; 1] = [FuncId(0)];

/// What is known about the assertion of a program that starts with `main`, and the reasons why it is not known.
/// Finding out leaves the program as it is.
fn outcome_and_reasons(source: &str) -> (Outcome, Vec<String>) {
    outcome_if(source, true)
}

fn outcome_if(source: &str, must_be_known: bool) -> (Outcome, Vec<String>) {
    let (m, names) = read(&format!(
        "{source}entry compute \"main\" main threads 1 1 1\n"
    ));
    let before = print(&m, &names);
    let mut reasons = Diags::new();
    let found = outcomes(
        &m,
        &ASKED,
        &[must_be_known],
        &mut Room::unlimited(),
        &names,
        &mut reasons,
    );
    assert_eq!(print(&m, &names), before);
    let reasons = reasons.iter().map(|d| d.code.to_string()).collect();
    (found[0], reasons)
}

fn outcome(source: &str) -> Outcome {
    let (found, reasons) = outcome_and_reasons(source);
    assert!(reasons.is_empty(), "{reasons:?}");
    found
}

#[test]
fn a_condition_is_known_through_calls_that_the_source_wants_expanded() {
    let source = |mark: &str, count: i32| {
        format!(
            r#"
fn static_assert(%0: bool) -> void {{ return }}
fn checked(%0/count: int) -> int{mark} {{
  %1 = lt %0, int(4) : bool
  call static_assert(%1)
  return %0
}}
fn main() -> int {{ %0 = call checked(int({count})) : int; return %0 }}
"#
        )
    };
    assert_eq!(outcome(&source(" inline", 3)), Outcome::Holds);
    assert_eq!(outcome(&source(" inline", 4)), Outcome::Fails);
    // Without the mark, the function is there for every caller.
    assert_eq!(outcome(&source("", 3)), Outcome::Unknown);
}

#[test]
fn a_condition_that_may_stay_unknown_only_fails_when_it_is_false() {
    let source = |condition: &str| {
        format!(
            r#"
fn has_value(%0: bool) -> void {{ return }}
fn main(%0/given: bool) -> void {{ call has_value({condition}); return }}
"#
        )
    };
    let outcome = |condition| outcome_if(&source(condition), false);
    assert_eq!(outcome("%0"), (Outcome::Holds, vec![]));
    assert_eq!(outcome("true"), (Outcome::Holds, vec![]));
    assert_eq!(outcome("false"), (Outcome::Fails, vec![]));
}

#[test]
fn a_condition_is_known_in_every_round_of_a_loop_that_is_written_out() {
    let source = |end: &str| {
        format!(
            r#"
fn static_assert(%0: bool) -> void {{ return }}
fn main(%0/n: int) -> void {{
  loop^1!4 (%1/i: int = int(0)) {{
    %2 = lt %1, {end} : bool
    if^2 %2 {{
      break^2
    }} else {{
      break^1
    }}
    %3 = lt %1, int(3) : bool
    call static_assert(%3)
    continue^1
  }} step () {{
    %4 = add %1, int(1) : int
    next^1 %4
  }}
  return
}}
"#
        )
    };
    assert_eq!(outcome(&source("int(3)")), Outcome::Holds);
    // The last of the four rounds has the number 3.
    assert_eq!(outcome(&source("int(4)")), Outcome::Fails);
    // Nobody knows how many rounds there are, and that is what the user has to change.
    let (_, reasons) = outcome_and_reasons(&source("%0"));
    assert_eq!(reasons, ["E40020"]);
}

#[test]
fn a_function_that_calls_itself_is_no_reason() {
    let source = |condition: &str| {
        format!(
            r#"
fn static_assert(%0: bool) -> void {{ return }}
fn main(%0/n: int) -> void {{
  %1 = add int(1), int(2) : int
  %2 = lt {condition}, int(4) : bool
  call static_assert(%2)
  call main(%0)
  return
}}
"#
        )
    };
    assert_eq!(outcome(&source("%1")), Outcome::Holds);
    assert_eq!(outcome(&source("%0")), Outcome::Unknown);
}

#[test]
fn one_call_that_fails_says_more_than_one_that_is_not_known() {
    let calls = ["%1", "false", "%1"].map(|c| format!("  call static_assert({c})\n"));
    let source = format!(
        r#"
fn static_assert(%0: bool) -> void {{ return }}
fn main(%0/n: int) -> void {{
  %1 = lt %0, int(3) : bool
{}  return
}}
"#,
        calls.concat()
    );
    assert_eq!(outcome(&source), Outcome::Fails);
}

#[test]
fn removing_leaves_everything_else() {
    let (mut m, names) = read(
        r#"
fn static_assert(%0: bool) -> void { return }
fn twice(%0: int) -> int { %1 = add %0, %0 : int; return %1 }
fn main(%0/n: int) -> int {
  %1 = lt %0, int(3) : bool
  if^1 %1 {
    call static_assert(%1)
    break^1
  } else {
    break^1
  }
  %2 = call twice(%0) : int
  return %2
}
"#,
    );
    remove(&mut m, &ASKED);
    assert_valid(&m, &names, "removing");
    let text = print(&m, &names).to_string();
    assert!(!text.contains("call static_assert"), "{text}");
    assert!(text.contains("call twice"), "{text}");
}
