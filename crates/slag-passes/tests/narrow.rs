//! Loading parts instead of whole values.

mod common;

use common::*;
use slag_base::{Diags, Names};
use slag_ir::*;
use slag_passes::*;

/// Puts readers in the place of their calls and loads what they look at.
fn narrowed(m: &Module<Mono>, names: &Names) -> Module<Mono> {
    let mut m = m.clone();
    let mut diags = Diags::new();
    let order = calls::callees_first(&m, names, &mut diags).unwrap();
    let reading = narrow::readers(&m, &order);
    calls::inline(
        &mut m,
        &order,
        &mut Room::unlimited(),
        &mut diags,
        |_, f| reading[f],
    )
    .unwrap();
    let order = calls::callees_first(&m, names, &mut diags).unwrap();
    narrow::narrow_all(&mut m, &order);
    let (mut t, funcs) = split(&mut m);
    for &f in &order {
        clean(&mut funcs[f].body, &mut t);
    }
    m
}

#[test]
fn random_programs_compute_the_same() {
    check_sizes(random::Options::default(), |m, n| Some(narrowed(m, n)));
}

const SCENE: &str = r#"
struct Light { color: float3, power: float }
struct Scene { lights: $Light[8], sun: float3 }
param @scene: cbuffer<$Scene> in handle
param @far: ptr<device, $Scene> in uniform
"#;

fn main_of(source: &str) -> String {
    let (m, names) = read(&format!("{SCENE}{source}"));
    let new = narrowed(&m, &names);
    assert_valid(&new, &names, "narrowing");
    let text = print(&new, &names).to_string();
    text[text.find("fn main").unwrap()..].into()
}

const POWER: &str = r#"
fn power(%0/this: $Scene, %1/i: int) -> float {
  %2 = field.0 %0 : $Light[8]
  %3 = elem %2, %1 : $Light
  %4 = field.1 %3 : float
  return %4
}
"#;

#[test]
fn a_method_loads_the_element_that_it_looks_at() {
    let main = r#"
fn main(%0/i: int) -> float {
  %1 = load @scene : cbuffer<$Scene>
  %2 = const_ptr %1 : ptr<uniform, $Scene>
  %3 = load %2 : $Scene
  %4 = call power(%3, %0) : float
  return %4
}
"#;
    expect(
        &main_of(&format!("{POWER}{main}")),
        r#"
        fn main(%0/i: int) -> float {
          %1 = load @scene : cbuffer<$Scene, target>
          %2 = const_ptr %1 : ptr<uniform, $Scene>
          %3 = field_ptr.0 %2 : ptr<uniform, $Light[8]>
          %4 = elem_ptr %3, %0 : ptr<uniform, $Light>
          %5 = load %4 : $Light
          %6 = field.1 %5 : float
          return %6
        }
        "#,
    );
}

/// A few numbers are loaded sooner than the function is copied.
#[test]
fn a_method_of_a_small_struct_stays_a_function() {
    let is_called = |numbers: u32| {
        let source = format!(
            r#"
struct Small {{ numbers: int[{numbers}] }}
param @small: cbuffer<$Small> in handle
fn fetch(%0/this: $Small, %1/i: int) -> int {{
  %2 = field.0 %0 : int[{numbers}]
  %3 = elem %2, %1 : int
  return %3
}}
fn main(%0/i: int) -> int {{
  %1 = load @small : cbuffer<$Small>
  %2 = const_ptr %1 : ptr<uniform, $Small>
  %3 = load %2 : $Small
  %4 = call fetch(%3, %0) : int
  return %4
}}
"#
        );
        main_of(&source).contains("call fetch")
    };
    assert!(is_called(7));
    assert!(!is_called(8));
}

/// A shader can write to memory of the device, and the source says that the value is the one from before.
#[test]
fn memory_that_changes_before_the_look_is_loaded_as_a_whole() {
    let main = |between: &str| {
        let main = format!(
            r#"
fn main(%0/i: int) -> float {{
  %1 = load @far : ptr<device, $Scene>
  %2 = load %1 : $Scene
  %3 = field_ptr.0 %1 : ptr<device, $Light[8]>
  %4 = elem_ptr %3, %0 : ptr<device, $Light>
  %5 = field_ptr.1 %4 : ptr<device, float>
  {between}
  %6 = call power(%2, %0) : float
  return %6
}}
"#
        );
        main_of(&format!("{POWER}{main}"))
    };
    expect(
        &main(""),
        r#"
        fn main(%0/i: int) -> float {
          %1 = load @far : ptr<device, $Scene>
          %2 = field_ptr.0 %1 : ptr<device, $Light[8]>
          %3 = elem_ptr %2, %0 : ptr<device, $Light>
          %4 = load %3 : $Light
          %5 = field.1 %4 : float
          return %5
        }
        "#,
    );
    let changed = main("store %5, float(1.0)");
    assert!(changed.contains(" = load %1 : $Scene\n"), "{changed}");
}

/// A round may write what the next one looks at. A constant buffer stays the same in all of them.
#[test]
fn a_look_in_a_loop_loads_only_from_memory_that_never_changes() {
    let main = |load: &str| {
        let main = format!(
            r#"
fn main(%0/n: int) -> float {{
  %1 = load @far : ptr<device, $Scene>
  %2 = load @scene : cbuffer<$Scene>
  %3 = const_ptr %2 : ptr<uniform, $Scene>
  %4 = load {load} : $Scene
  %5 = field_ptr.1 %1 : ptr<device, float3>
  %6 = field.0 %4 : $Light[8]
  %7 = loop^1 (%8/i: int = int(0)) : float {{
    %9 = elem %6, %8 : $Light
    %10 = field.1 %9 : float
    %11 = lt %8, %0 : bool
    if^2 %11 {{
      break^2
    }} else {{
      break^1 %10
    }}
    %12 = field.0 %9 : float3
    store %5, %12
    continue^1 %8
  }} step (%13: int) {{
    %14 = add %13, int(1) : int
    next^1 %14
  }}
  return %7
}}
"#
        );
        main_of(&main)
    };
    let constant = main("%3");
    assert!(!constant.contains(": $Scene\n"), "{constant}");
    let changed = main("%1");
    assert!(changed.contains(" = load %1 : $Scene\n"), "{changed}");
}

/// The whole value is needed anyway, and loading a part of it once more would only add to it.
#[test]
fn a_value_that_is_also_used_as_a_whole_stays() {
    let main = r#"
fn main(%0/i: int) -> $Scene {
  %1 = load @scene : cbuffer<$Scene>
  %2 = const_ptr %1 : ptr<uniform, $Scene>
  %3 = load %2 : $Scene
  %4 = field.0 %3 : $Light[8]
  %5 = elem %4, %0 : $Light
  %6 = field.0 %5 : float3
  %7 = with_field.1 %3, %6 : $Scene
  return %7
}
"#;
    let text = main_of(main);
    assert!(text.contains(" = load %2 : $Scene\n"), "{text}");
    assert_eq!(text.matches(" = load ").count(), 2, "{text}");
}

/// Each load gets the parts that are there when it runs, and not those that an earlier one has read.
#[test]
fn a_second_load_sees_what_was_stored_in_between() {
    let kept = "shared @kept: $Scene in shared";
    let main = r#"
fn main(%0/power: float) -> float {
  %1 = load @kept : $Scene
  %2 = field.0 %1 : $Light[8]
  %3 = elem %2, int(2) : $Light
  %4 = field.1 %3 : float
  %5 = field_ptr.0 @kept : ptr<shared, $Light[8]>
  %6 = elem_ptr %5, int(2) : ptr<shared, $Light>
  %7 = field_ptr.1 %6 : ptr<shared, float>
  store %7, %0
  %8 = load @kept : $Scene
  %9 = field.0 %8 : $Light[8]
  %10 = elem %9, int(2) : $Light
  %11 = field.1 %10 : float
  %12 = add %4, %11 : float
  return %12
}
"#;
    expect(
        &main_of(&format!("{kept}{main}")),
        r#"
        fn main(%0/power: float) -> float {
          %1 = field_ptr.0 @kept : ptr<shared, $Light[8]>
          %2 = elem_ptr %1, int(2) : ptr<shared, $Light>
          %3 = load %2 : $Light
          %4 = field.1 %3 : float
          %5 = field_ptr.0 @kept : ptr<shared, $Light[8]>
          %6 = elem_ptr %5, int(2) : ptr<shared, $Light>
          %7 = field_ptr.1 %6 : ptr<shared, float>
          store %7, %0
          %8 = field_ptr.0 @kept : ptr<shared, $Light[8]>
          %9 = elem_ptr %8, int(2) : ptr<shared, $Light>
          %10 = load %9 : $Light
          %11 = field.1 %10 : float
          %12 = add %4, %11 : float
          return %12
        }
        "#,
    );
}
