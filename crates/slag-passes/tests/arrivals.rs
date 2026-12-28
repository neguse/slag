//! Barriers that not all threads of a group reach.

mod common;

use common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_passes::*;

/// What is said about the function `main` of a shader with groups of eight threads in a row.
///
/// `%0` is the number of the thread, `%1` that of the group, and `%5` the one among all threads.
/// `@counts` is a buffer that threads write to, `@fixed` one that they only read.
fn said(lang: Lang, body: &str, others: &str) -> Vec<String> {
    let text = format!(
        r#"
        entry compute "main" main threads 8 1 1
        param @counts: structured<uint, rw> in handle bind(descriptor 0 0)
        param @fixed: structured<uint, ro> in handle bind(descriptor 0 1)
        shared @one: uint in shared
        fn main(%0: uint sys(SV_GroupIndex 0), %1: uint3 sys(SV_GroupID 0), %5: uint3 sys(SV_DispatchThreadID 0)) -> void {{
          %2/mine = lt %0, uint(4) : bool
          %3 = swizzle.x %1 : uint
          %4/ours = lt %3, uint(4) : bool
          {body}
          return
        }}
        {others}
        "#
    );
    said_of(&text, lang)
}

fn said_of(text: &str, lang: Lang) -> Vec<String> {
    let (mut m, names) = read(text);
    let mut diags = Diags::new();
    let order = calls::callees_first(&m, &names, &mut diags).unwrap();
    arrivals::check(&mut m, &order, &newest(lang), &mut diags);
    diags.iter().map(|d| d.message.to_string()).collect()
}

const MISSED: &str = "not all threads of a group reach this barrier, and the others wait for them";
const CALL: &str = "not all threads of a group reach this call, and the others wait for them in it";
const DOUBT: &str =
    "browsers refuse this barrier, because they cannot tell that all threads of a group reach it";
const ORDER: &str =
    "not all threads of a group reach this barrier, and in WGSL the others wait for them";
const LOAD: &str =
    "not all threads of a group reach this 'workgroupUniformLoad', and the others wait for them";

/// What every target says, and what only WGSL adds.
#[track_caller]
fn finds(body: &str, everywhere: &[&str], in_wgsl: &[&str]) {
    assert_eq!(said(Lang::Spirv, body, ""), everywhere);
    assert_eq!(said(Lang::Wgsl, body, ""), in_wgsl);
}

#[test]
fn a_branch_that_a_thread_chooses_is_found() {
    let branch =
        |c: &str| format!("if^1 {c} {{ barrier.sync.shared\n break^1 }} else {{ break^1 }}");
    finds(&branch("%2"), &[MISSED], &[MISSED]);
    finds(&branch("%4"), &[], &[]);
    let cases = |v: &str| {
        format!(
            "switch^1 {v} {{ case uint(1) {{ barrier.sync.shared\n break^1 }} case default {{ break^1 }} }}"
        )
    };
    finds(&cases("%0"), &[MISSED], &[MISSED]);
    finds(&cases("%3"), &[], &[]);
}

/// The groups lie in a row, so the second number of a thread is the same for all of a group.
#[test]
fn the_components_of_a_number_count_on_their_own() {
    let branch = |k: &str| {
        format!(
            "%6 = swizzle.{k} %5 : uint\n %7 = lt %6, uint(3) : bool\n if^1 %7 {{ barrier.sync.shared\n break^1 }} else {{ break^1 }}"
        )
    };
    finds(&branch("x"), &[MISSED], &[MISSED]);
    // Browsers look at the number as a whole.
    finds(&branch("y"), &[], &[DOUBT]);
}

/// What the threads do on the other side of a branch keeps nobody from this one.
#[test]
fn the_other_side_of_a_branch_does_not_count() {
    let wait = "barrier.sync.shared";
    let leave = "if^2 %2 { return } else { break^2 }";
    let sides = |a: &str, b: &str| format!("if^1 %4 {{ {a}\n break^1 }} else {{ {b}\n break^1 }}");
    finds(&sides(leave, wait), &[], &[]);
    finds(&sides(wait, leave), &[], &[]);
    finds(
        &sides("", &format!("{leave}\n {wait}")),
        &[MISSED],
        &[MISSED],
    );
    // One case falls into the next.
    let cases = |end: &str| {
        format!(
            "switch^1 %3 {{ case uint(1) {{ if^2 %2 {{ break^1 }} else {{ break^2 }}\n {end} }} case default {{ {wait}\n break^1 }} }}"
        )
    };
    finds(&cases("break^1"), &[], &[]);
    finds(&cases("fallthrough"), &[MISSED], &[MISSED]);
}

/// All threads leave the loop in the same round, but WGSL sees only that they go different ways.
#[test]
fn a_decision_whose_ways_end_alike_parts_nobody() {
    let body = |other: &str| {
        format!(
            r#"
            loop^1 () {{
              if^3 %4 {{ continue^1 }} else {{ break^3 }}
              barrier.sync.shared
              if^2 %2 {{ break^1 }} else {{ {other} }}
            }} step () {{ next^1 }}
            "#
        )
    };
    finds(&body("break^1"), &[], &[DOUBT]);
    finds(&body("continue^1"), &[MISSED], &[MISSED]);
}

/// A thread that leaves a loop early misses what comes in later rounds, but not what comes behind the loop.
#[test]
fn leaving_a_loop_counts_for_its_rounds() {
    let body = |c: &str, before: &str, after: &str, behind: &str| {
        format!(
            r#"
            loop^1 () {{
              {before}
              if^2 {c} {{ break^1 }} else {{ break^2 }}
              {after}
              continue^1
            }} step () {{ next^1 }}
            {behind}
            "#
        )
    };
    let wait = "barrier.sync.shared";
    finds(&body("%2", wait, "", ""), &[MISSED], &[MISSED]);
    finds(&body("%2", "", wait, ""), &[MISSED], &[MISSED]);
    finds(&body("%2", "", "", wait), &[], &[]);
    finds(&body("%4", wait, wait, wait), &[], &[]);
    // This leaves the loop together with something around it.
    let farther = body("%4", wait, "if^3 %2 { break^4 } else { break^3 }", "");
    finds(
        &format!("block^4 {{ {farther} break^4 }}"),
        &[MISSED],
        &[MISSED],
    );
}

/// One that goes on with the next round misses only what stands in between. The rules of WGSL do not follow it that far.
#[test]
fn going_on_with_the_next_round_skips_the_rest_of_this_one() {
    let body = |before: &str, after: &str, step: &str| {
        format!(
            r#"
            loop^1 () {{
              {before}
              if^2 %4 {{ break^1 }} else {{ break^2 }}
              if^3 %2 {{ continue^1 }} else {{ break^3 }}
              {after}
              continue^1
            }} step () {{
              {step}
              next^1
            }}
            "#
        )
    };
    let wait = "barrier.sync.shared";
    finds(&body("", wait, ""), &[MISSED], &[MISSED]);
    finds(&body(wait, "", ""), &[], &[DOUBT]);
    finds(&body("", "", wait), &[], &[DOUBT]);
}

#[test]
fn leaving_the_function_skips_all_that_follows() {
    let wait = "barrier.sync.shared";
    let leave = |c: &str| format!("if^1 {c} {{ return }} else {{ break^1 }}");
    finds(&format!("{}\n{wait}", leave("%2")), &[MISSED], &[MISSED]);
    finds(&format!("{wait}\n{}", leave("%2")), &[], &[]);
    finds(&format!("{}\n{wait}", leave("%4")), &[], &[]);
    let in_a_loop = format!(
        "loop^5 () {{ if^6 %4 {{ break^5 }} else {{ break^6 }}\n {wait}\n {}\n continue^5 }} step () {{ next^5 }}",
        leave("%2")
    );
    finds(&in_a_loop, &[MISSED], &[MISSED]);
}

/// Another thread can have changed what is read from memory, unless nobody writes there.
#[test]
fn browsers_doubt_what_comes_from_memory() {
    let read = |from: &str, access: &str| {
        format!(
            r#"
            %6 = load @{from} : structured<uint, {access}>
            %7 = buf_ptr %6, uint(1) : ptr<storage, uint>
            %8 = load %7 : uint
            %9 = lt %8, uint(3) : bool
            if^1 %9 {{ barrier.sync.shared
              break^1 }} else {{ break^1 }}
            "#
        )
    };
    finds(&read("counts", "rw"), &[], &[DOUBT]);
    finds(&read("fixed", "ro"), &[], &[]);
    let shared = |op: &str| {
        format!(
            "%6 = {op} @one : uint\n %7 = lt %6, uint(3) : bool\n if^1 %7 {{ barrier.sync.shared\n break^1 }} else {{ break^1 }}"
        )
    };
    finds(&shared("load"), &[], &[DOUBT]);
    finds(&shared("uniform_load"), &[], &[]);
}

/// The waves of a group are equally large, but what they find together can differ from wave to wave.
#[test]
fn browsers_know_that_waves_are_equally_large() {
    let decided = |by: &str| {
        format!(
            "%6 = {by} : uint\n %7 = lt %6, uint(3) : bool\n if^1 %7 {{ barrier.sync.shared\n break^1 }} else {{ break^1 }}"
        )
    };
    finds(&decided("wave.lane_count"), &[], &[]);
    finds(&decided("wave.sum %0"), &[], &[DOUBT]);
}

/// Only in WGSL a barrier that orders the accesses to buffers waits as well.
#[test]
fn other_barriers_wait_in_wgsl() {
    let body = "if^1 %2 { barrier.buffers\n break^1 } else { break^1 }";
    finds(body, &[], &[ORDER]);
}

/// This gives all threads of a group the same, and so it waits for them.
#[test]
fn a_load_for_the_group_waits() {
    let body = "if^1 %2 { %6 = uniform_load @one : uint\n break^1 } else { break^1 }";
    assert_eq!(said(Lang::Wgsl, body, ""), [LOAD]);
}

#[test]
fn a_function_with_a_barrier_waits_like_one() {
    let others = r#"
        fn meet(%0: bool) -> void {
          if^1 %0 { barrier.sync.shared
            break^1 } else { break^1 }
          return
        }
    "#;
    let told = |body: &str| said(Lang::Metal, body, others);
    assert_eq!(
        told("if^1 %2 { call meet(%4)\n break^1 } else { break^1 }"),
        [CALL]
    );
    assert_eq!(told("call meet(%4)"), [""; 0]);
    // What the function gets from everybody differs.
    assert_eq!(told("call meet(%2)"), [MISSED]);
    assert_eq!(told("call meet(%2)\n call meet(%4)"), [""; 0]);
}

/// A group of one thread always meets itself, but the rules of WGSL do not know that.
#[test]
fn one_thread_waits_for_nobody() {
    let shader = |name: &str, threads: u32| {
        format!(
            r#"
            entry compute "{name}" {name} threads {threads} 1 1
            fn {name}(%0: uint3 sys(SV_DispatchThreadID 0)) -> void {{
              %1 = swizzle.x %0 : uint
              %2 = lt %1, uint(4) : bool
              if^1 %2 {{ barrier.sync.shared
                break^1 }} else {{ break^1 }}
              return
            }}
            "#
        )
    };
    let alone = shader("alone", 1);
    assert_eq!(said_of(&alone, Lang::Spirv), [""; 0]);
    assert_eq!(said_of(&alone, Lang::Wgsl), [DOUBT]);
    // Another shader in the same file changes nothing for this one.
    let both = format!("{alone}{}", shader("many", 8));
    assert_eq!(said_of(&both, Lang::Spirv), [MISSED]);
}

/// Where the number of a thread is a variable of the shader, every function can read it.
#[test]
fn functions_see_the_threads_of_the_shader_that_runs_them() {
    let told = |threads: u32, number: &str| {
        let text = format!(
            r#"
            entry compute "main" main threads {threads} 1 1
            input @id: uint3 in input sys(SV_DispatchThreadID 0) entry 0
            fn meet() -> void {{
              {number}
              %2 = lt %1, uint(4) : bool
              if^1 %2 {{ barrier.sync.shared
                break^1 }} else {{ break^1 }}
              return
            }}
            fn main() -> void {{
              call meet()
              return
            }}
            "#
        );
        said_of(&text, Lang::Spirv)
    };
    let whole = "%0 = load @id : uint3\n %1 = swizzle.x %0 : uint";
    let one =
        |k: u32| format!("%0 = elem_ptr @id, int({k}) : ptr<input, uint>\n %1 = load %0 : uint");
    assert_eq!(told(8, whole), [MISSED]);
    assert_eq!(told(8, &whole.replace(".x", ".y")), [""; 0]);
    assert_eq!(told(8, &one(0)), [MISSED]);
    assert_eq!(told(8, &one(1)), [""; 0]);
    assert_eq!(told(1, whole), [""; 0]);
}
