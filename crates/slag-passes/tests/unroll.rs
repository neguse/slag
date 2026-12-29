//! Writing out the rounds of loops.

mod common;

use common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_passes::unroll::{unroll, unroll_known};
use slag_passes::*;

fn order(m: &Module<Mono>) -> Vec<FuncId> {
    m.funcs.ids().collect()
}

fn cleaned(m: &Module<Mono>) -> Module<Mono> {
    let mut m = m.clone();
    let (mut t, funcs) = split(&mut m);
    for (_, f) in funcs.iter_mut() {
        clean(&mut f.body, &mut t);
    }
    m
}

/// The module with the marked loops written out and cleaned, or the numbers and messages of what is wrong.
fn written_out(source: &str) -> Result<String, Vec<String>> {
    let (m, names) = read(source);
    let mut m = cleaned(&m);
    let mut diags = Diags::new();
    let order = order(&m);
    if unroll(&mut m, &order, &mut Room::unlimited(), &mut diags).is_none() {
        let texts = diags.iter().map(|d| format!("{}: {}", d.code, d.message));
        return Err(texts.collect());
    }
    assert_valid(&m, &names, "writing out");
    let m = cleaned(&m);
    assert_valid(&m, &names, "cleaning");
    Ok(print(&m, &names).to_string())
}

/// Loops that are known without a call are written out first, so that a mistake in them is one of the function.
#[test]
fn only_loops_that_need_no_call_are_written_out_first() {
    let source = |end: &str| {
        format!(
            "fn sum(%0/n: int) -> int {{
              %1 = loop^1!4 (%2/i: int = int(0), %3/s: int = int(0)) : int {{
                %4 = lt %2, {end} : bool
                if^2 %4 {{ break^2 }} else {{ break^1 %3 }}
                %5 = add %3, %2 : int
                continue^1 %5
              }} step (%6: int) {{
                %7 = add %2, int(1) : int
                next^1 %7, %6
              }}
              return %1
            }}"
        )
    };
    for (end, is_known) in [("int(4)", true), ("%0", false)] {
        let (m, names) = read(&source(end));
        let mut m = cleaned(&m);
        let order = order(&m);
        assert_eq!(
            unroll_known(&mut m, &order, &Room::unlimited()),
            is_known,
            "{end}"
        );
        assert_valid(&m, &names, "writing out");
        let text = print(&cleaned(&m), &names).to_string();
        assert_eq!(text.contains("loop"), !is_known, "{text}");
        assert_eq!(text.contains("return int(6)"), is_known, "{text}");
    }
}

/// Nobody has to ask for this, because nothing of such a loop ever runs.
#[test]
fn loops_that_end_before_their_first_round_are_taken_out() {
    let source = |start: &str, flags: &str, before: &str| {
        format!(
            "param @out: structured<int, rw> in handle
            fn sum(%0/n: int) -> int {{
              %1 = loop^1{flags} (%2/i: int = {start}, %3/s: int = int(7)) : int {{
                {before}
                %4 = add %2, int(2) : int
                block^3 {{
                  %5 = lt %4, int(2) : bool
                  if^2 %5 {{ break^3 }} else {{ break^1 %3 }}
                }}
                %6 = load @out : structured<int, rw>
                %7 = buf_ptr %6, %2 : ptr<storage, int>
                store %7, %3
                %8 = add %3, %2 : int
                continue^1 %8
              }} step (%9: int) {{
                %10 = add %2, int(1) : int
                next^1 %10, %9
              }}
              return %1
            }}"
        )
    };
    let store = "%11 = load @out : structured<int, rw>
                %12 = buf_ptr %11, int(0) : ptr<storage, int>
                store %12, int(1)";
    // The mark of another loop, whose end only a call decides, does not keep it.
    for (start, flags, before, is_idle) in [
        ("int(0)", "", "", true),
        ("int(5)", "!2", "", true),
        ("int(-1)", "", "", false),
        ("%0", "", "", false),
        ("int(0)", "", store, false),
    ] {
        let text = source(start, flags, before);
        let (m, names) = read(&text);
        let mut m = cleaned(&m);
        let order = order(&m);
        let changed = unroll_known(&mut m, &order, &Room::unlimited());
        assert_eq!(changed, is_idle, "{text}");
        assert_valid(&m, &names, "taking loops out");
        let text = print(&cleaned(&m), &names).to_string();
        assert_eq!(text.contains("loop"), !is_idle, "{text}");
        assert_eq!(text.contains("return int(7)"), is_idle, "{text}");
        assert_eq!(text.contains("store"), !is_idle, "{text}");
    }
}

/// A loop whose rounds only a call decides stays, and the others in its function go all the same.
#[test]
fn a_loop_that_stays_does_not_keep_the_idle_ones() {
    let one = |id: u32, start: &str, end: &str, flags: &str| {
        let [a, b, c, d] = [id, id + 1, id + 2, id + 3];
        format!(
            "loop^{id}{flags} (%{a}: int = {start}) {{
              %{b} = lt %{a}, {end} : bool
              if^{} %{b} {{ break^{} }} else {{ break^{id} }}
              %{c} = load @out : structured<int, rw>
              %{d} = buf_ptr %{c}, %{a} : ptr<storage, int>
              store %{d}, %{a}
              continue^{id}
            }} step () {{
              %{} = add %{a}, int(1) : int
              next^{id} %{}
            }}",
            id + 1,
            id + 1,
            id + 4,
            id + 4,
        )
    };
    let text = format!(
        "param @out: structured<int, rw> in handle
        fn fill(%0/n: int) -> void {{
          {}
          {}
          return
        }}",
        one(10, "int(0)", "%0", "!4"),
        one(20, "int(3)", "int(3)", ""),
    );
    let (m, names) = read(&text);
    let mut m = cleaned(&m);
    let order = order(&m);
    assert!(unroll_known(&mut m, &order, &Room::unlimited()));
    assert_valid(&m, &names, "taking loops out");
    let text = print(&cleaned(&m), &names).to_string();
    assert_eq!(text.matches("loop").count(), 1, "{text}");
}

#[test]
fn random_programs_compute_the_same() {
    for (is_clean, most) in [(false, 0), (true, 0), (true, 4)] {
        check_sizes(random::Options::default(), |m, _| {
            let mut m = m.clone();
            for (_, f) in m.funcs.iter_mut() {
                for (_, i) in f.body.insts.iter_mut().filter(|(_, i)| i.op == Op::Loop) {
                    i.flags = flags::FORCE_UNROLL;
                    // A loop of these programs has at most three rounds.
                    i.data = most;
                }
            }
            if is_clean {
                m = cleaned(&m);
            }
            let mut diags = Diags::new();
            let order = order(&m);
            let any = unroll(&mut m, &order, &mut Room::unlimited(), &mut diags);
            let messages: Vec<_> = diags.iter().map(|d| d.message.to_string()).collect();
            assert!(any.is_some(), "{messages:?}");
            for (_, f) in m.funcs.iter() {
                let mut left = f.body.walk().into_iter().map(|i| f.body.insts[i].op);
                assert!(left.all(|op| op != Op::Loop), "a loop is left");
            }
            Some(m)
        });
    }
}

#[test]
fn a_loop_with_a_constant_end_becomes_straight_code() {
    let text = written_out(
        r#"
fn sum(%0/x: float) -> float {
  %1 = loop^1!4 (%2/i: int = int(0), %3/s: float = float(0)) : float {
    %4 = lt %2, int(3) : bool
    if^2 %4 {
      break^2
    } else {
      break^1 %3
    }
    %5 = cast %2 : float
    %6 = mul %0, %5 : float
    %7 = add %3, %6 : float
    continue^1 %7
  } step (%8: float) {
    %9 = add %2, int(1) : int
    next^1 %9, %8
  }
  return %1
}
"#,
    );
    expect(
        &text.unwrap(),
        r#"
        fn sum(%0/x: float) -> float {
          %1 = mul %0, float(0.0) : float
          %2/s = add float(0.0), %1 : float
          %3 = mul %0, float(1.0) : float
          %4/s = add %2, %3 : float
          %5 = mul %0, float(2.0) : float
          %6/s = add %4, %5 : float
          return %6
        }
        "#,
    );
}

#[test]
fn an_exit_that_is_not_known_leaves_all_rounds_that_follow() {
    let text = written_out(
        r#"
fn first(%0/key: int, %1/keys: int3) -> int {
  %2 = loop^1!4 (%3/i: int = int(0)) : int {
    %4 = lt %3, int(3) : bool
    if^2 %4 {
      break^2
    } else {
      break^1 int(-1)
    }
    %5 = elem %1, %3 : int
    %6 = eq %5, %0 : bool
    if^3 %6 {
      break^1 %3
    } else {
      break^3
    }
    continue^1
  } step () {
    %7 = add %3, int(1) : int
    next^1 %7
  }
  return %2
}
"#,
    );
    expect(
        &text.unwrap(),
        r#"
        fn first(%0/key: int, %1/keys: int3) -> int {
          %2 = block^0 : int {
            %3 = swizzle.x %1 : int
            %4 = eq %3, %0 : bool
            if^3 %4 {
              break^0 int(0)
            } else {
              break^3
            }
            %5 = swizzle.y %1 : int
            %6 = eq %5, %0 : bool
            if^8 %6 {
              break^0 int(1)
            } else {
              break^8
            }
            %7 = swizzle.z %1 : int
            %8 = eq %7, %0 : bool
            if^13 %8 {
              break^0 int(2)
            } else {
              break^13
            }
            break^0 int(-1)
          }
          return %2
        }
        "#,
    );
}

#[test]
fn the_end_of_a_loop_can_depend_on_the_round_of_another_one() {
    // The inner loop finds its end in a struct with a part that nobody knows, and leaves a `switch` on its way.
    let text = written_out(
        r#"
struct State { left: int, x: float }
fn triangle(%0/x: float) -> float {
  %1 = loop^1!4 (%2/i: int = int(0), %3/s: float = float(0)) : float {
    %4 = lt %2, int(3) : bool
    if^2 %4 {
      break^2
    } else {
      break^1 %3
    }
    %5 = make %2, %3 : $State
    %6 = loop^3!4 (%7/state: $State = %5) : float {
      %8 = field.0 %7 : int
      %9 = switch^4 %8 : int {
        case int(0) {
          %10 = field.1 %7 : float
          break^3 %10
        }
        case int(1) {
          fallthrough
        }
        case default {
          break^4 %8
        }
      }
      %11 = field.1 %7 : float
      %12 = add %11, %0 : float
      %13 = sub %9, int(1) : int
      %14 = make %13, %12 : $State
      continue^3 %14
    } step (%15: $State) {
      next^3 %15
    }
    continue^1 %6
  } step (%16: float) {
    %17 = add %2, int(1) : int
    next^1 %17, %16
  }
  return %1
}
"#,
    );
    expect(
        &text.unwrap(),
        r#"
        struct State { left: int, x: float }
        fn triangle(%0/x: float) -> float {
          %1/s = add float(0.0), %0 : float
          %2 = add %1, %0 : float
          %3/s = add %2, %0 : float
          return %3
        }
        "#,
    );
}

/// A loop with `rounds` rounds around one with `inside`. `outer` and `inner` are what follows `loop`, with the number and the flags.
fn two_loops(outer: [&str; 2], rounds: &str, inner: [&str; 2], inside: &str) -> String {
    let ([outer_most, outer], [inner_most, inner]) = (outer, inner);
    format!(
        r#"
fn count(%0/n: int) -> int {{
  %1 = loop{outer_most}^1{outer} (%2/i: int = int(0), %3/s: int = int(0)) : int {{
    %4 = lt %2, {rounds} : bool
    if^2 %4 {{
      break^2
    }} else {{
      break^1 %3
    }}
    %5 = loop{inner_most}^3{inner} (%6/j: int = int(0), %7/t: int = %3) : int {{
      %8 = lt %6, {inside} : bool
      if^4 %8 {{
        break^4
      }} else {{
        break^3 %7
      }}
      %9 = add %7, %0 : int
      continue^3 %9
    }} step (%10: int) {{
      %11 = add %6, int(1) : int
      next^3 %11, %10
    }}
    continue^1 %5
  }} step (%12: int) {{
    %13 = add %2, int(1) : int
    next^1 %13, %12
  }}
  return %1
}}
"#
    )
}

#[test]
fn a_loop_without_a_known_end_is_refused() {
    let refused = |a, b: &str, c, d: &str| written_out(&two_loops(a, b, c, d));
    let (plain, marked) = (["", ""], ["", "!4"]);
    let unknown = "E40020: '[ForceUnroll]' writes out all rounds of this loop, but how many there are is known only when the program runs";
    // The end of the inner loop is known only when the outer one is written out, too.
    assert_eq!(
        refused(plain, "int(3)", marked, "%2").unwrap_err(),
        [unknown]
    );
    assert!(refused(marked, "int(3)", marked, "%2").is_ok());
    // Only the outer one is to blame, although the end of the inner one is not known either.
    assert_eq!(refused(marked, "%0", marked, "%0").unwrap_err(), [unknown]);
    // The number counts how many rounds may begin, and the last one only finds out that the loop is over.
    assert!(refused([".4", "!4"], "int(3)", plain, "%0").is_ok());
    assert_eq!(
        refused([".3", "!4"], "int(3)", plain, "%0").unwrap_err(),
        ["E40020: this loop goes on after 2 rounds, and its '[ForceUnroll]' allows no more"]
    );
    assert_eq!(
        refused([".2", "!4"], "%0", plain, "%0").unwrap_err(),
        ["E40020: this loop may go on after 1 round, and its '[ForceUnroll]' allows no more"]
    );
    assert!(refused(marked, "int(4096)", plain, "%0").is_ok());
    assert_eq!(
        refused(marked, "int(4097)", plain, "%0").unwrap_err(),
        [
            "E40020: '[ForceUnroll]' writes out all rounds of this loop, but the loop goes on after 4096 rounds"
        ]
    );
}

#[test]
fn rounds_of_loops_inside_each_other_end_at_a_size() {
    let marked = ["", "!4"];
    let source = two_loops(marked, "int(4096)", marked, "int(4096)");
    assert_eq!(
        written_out(&source).unwrap_err(),
        [
            "E40020: '[ForceUnroll]' writes out all rounds of this loop, and the program gets more than 1048576 instructions that way"
        ]
    );
}
