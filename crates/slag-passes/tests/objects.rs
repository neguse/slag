//! Ray queries, which stay in the variable where they were made.

use crate::common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_passes::*;

fn settled(text: &str) -> (String, String) {
    let (mut m, names) = read(text);
    let mut diags = Diags::new();
    objects::settle(&mut m, &mut Room::unlimited(), &names, &mut diags);
    let order = calls::callees_first(&m, &names, &mut diags).unwrap();
    let m: Module<Mono> = compact::compact(&m, &order);
    let problems = verify(&m, &names);
    let text = print(&m, &names).to_string();
    assert!(problems.is_empty(), "{problems:#?}\n{text}");
    let said = diags.iter().map(|d| format!("{} {}\n", d.code, d.message));
    (text, said.collect())
}

/// A constructor, a function that starts a search and one that reads its result, as the source has them.
#[test]
fn a_query_that_moves_through_functions_is_one_variable() {
    let (text, said) = settled(
        r#"
struct Search { query: rayquery<4>, steps: uint }
param @scene: accel in handle bind(descriptor 0 0)
fn empty() -> rayquery<4> {
  %0 = var : ptr<local, rayquery<4>>
  %1 = load %0 : rayquery<4>
  return %1
}
fn started(%0/reach: float) -> rayquery<4> {
  %1 = call empty() : rayquery<4>
  %2/q = var "q" : ptr<local, rayquery<4>>
  store %2, %1
  %3 = load @scene : accel
  ray_query.trace %2, %3, uint(4), uint(255), zero<float3>, float(0.0), zero<float3>, %0
  %4 = load %2 : rayquery<4>
  return %4
}
fn distance(%0/s: inout ptr<local, $Search>) -> float {
  %1 = field_ptr.0 %0 : ptr<local, rayquery<4>>
  %2 = ray_query.proceed %1 : bool
  %3 = ray_query_get.distance.committed %1 : float
  return %3
}
fn main(%0/reach: float) -> float {
  %1/s = var "s" : ptr<local, $Search>
  %2 = field_ptr.0 %1 : ptr<local, rayquery<4>>
  %3 = call started(%0) : rayquery<4>
  store %2, %3
  %4 = call distance(%1) : float
  return %4
}
entry fragment "main" main
"#,
    );
    assert_eq!(said, "");
    expect(
        &text,
        r#"
param @scene: accel in handle bind(descriptor 0 0)
fn main(%0/reach: float) -> float {
  %1/q = var "s" : ptr<local, rayquery<4>>
  %2 = load @scene : accel
  ray_query.trace %1, %2, uint(4), uint(255), zero<float3>, float(0.0), zero<float3>, %0
  %3 = ray_query.proceed %1 : bool
  %4 = ray_query_get.distance.committed %1 : float
  return %4
}
entry fragment "main" main
"#,
    );
}

#[test]
fn a_query_that_is_needed_twice_is_a_copy() {
    let (_, said) = settled(
        r#"
fn main() -> float {
  %0/a = var "a" : ptr<local, rayquery<0>>
  %1/b = var "b" : ptr<local, rayquery<0>>
  %2 = ray_query.proceed %0 : bool
  %3 = load %0 : rayquery<0>
  store %1, %3
  %4 = ray_query.proceed %0 : bool
  %5 = ray_query_get.distance.committed %1 : float
  return %5
}
entry fragment "main" main
"#,
    );
    assert_eq!(
        said,
        "S0001 slag does not support copies of a ray query or a hit object yet\n"
    );
}

/// Both variables get what is read once, so neither of them can become the other one.
#[test]
fn a_query_that_goes_to_two_variables_is_a_copy() {
    let (_, said) = settled(
        r#"
fn main() -> float {
  %0/a = var "a" : ptr<local, rayquery<0>>
  %1/b = var "b" : ptr<local, rayquery<0>>
  %2/c = var "c" : ptr<local, rayquery<0>>
  %3 = ray_query.proceed %0 : bool
  %4 = load %0 : rayquery<0>
  store %1, %4
  store %2, %4
  %5 = ray_query.proceed %1 : bool
  %6 = ray_query_get.distance.committed %2 : float
  return %6
}
entry fragment "main" main
"#,
    );
    assert_eq!(
        said,
        "S0001 slag does not support copies of a ray query or a hit object yet\n"
    );
}

/// The variable outside keeps what the last round has found, so the one inside becomes the same.
#[test]
fn a_loop_can_give_its_query_to_a_variable_outside() {
    let (text, said) = settled(
        r#"
fn main(%0: bool) -> float {
  %1/kept = var "kept" : ptr<local, rayquery<0>>
  loop^9 () {
    %2/q = var "q" : ptr<local, rayquery<0>>
    %3 = ray_query.proceed %2 : bool
    %4 = load %2 : rayquery<0>
    store %1, %4
    if^8 %0 {
      break^9
    } else {
      break^8
    }
    continue^9
  } step () {
    next^9
  }
  %5 = ray_query_get.distance.committed %1 : float
  return %5
}
entry fragment "main" main
"#,
    );
    assert_eq!(said, "");
    expect(
        &text,
        r#"
fn main(%0: bool) -> float {
  %1/kept = var "kept" : ptr<local, rayquery<0>>
  loop^1 () {
    %2 = ray_query.proceed %1 : bool
    if^3 %0 {
      break^1
    } else {
      break^3
    }
    continue^1
  } step () {
    next^1
  }
  %3 = ray_query_get.distance.committed %1 : float
  return %3
}
entry fragment "main" main
"#,
    );
}

/// The query of the loop is a new one in every round, and the one before the loop has to stay as it was.
#[test]
fn a_loop_cannot_take_the_query_from_before_it() {
    let (_, said) = settled(
        r#"
fn main(%0: bool) -> void {
  %1/first = var "first" : ptr<local, rayquery<0>>
  %2 = ray_query.proceed %1 : bool
  loop^9 () {
    %3/q = var "q" : ptr<local, rayquery<0>>
    %4 = load %1 : rayquery<0>
    store %3, %4
    %5 = ray_query.proceed %3 : bool
    if^8 %5 {
      break^9
    } else {
      break^8
    }
    continue^9
  } step () {
    next^9
  }
  return
}
entry fragment "main" main
"#,
    );
    assert_eq!(
        said,
        "S0001 slag does not support copies of a ray query or a hit object yet\n"
    );
}

/// A function that only looks at a hit gets a value of its own in the source. The variable of the caller does as well.
#[test]
fn a_function_can_look_at_a_hit() {
    let (text, said) = settled(
        r#"
fn key(%0/hit: hitobject) -> uint {
  %1/hit = var "hit" : ptr<local, hitobject>
  store %1, %0
  %2 = hit_object_get.instance_id %1 : uint
  return %2
}
fn main() -> uint {
  %0/h = var "h" : ptr<local, hitobject>
  hit_object.miss %0, uint(0), uint(1), zero<float3>, float(0.0), zero<float3>, float(1.0)
  %1 = load %0 : hitobject
  %2 = call key(%1) : uint
  reorder_thread %0, %2, uint(4)
  hit_object.set_record %0, %2
  %3 = hit_object_get.record %0 : uint
  return %3
}
entry raygeneration "main" main
"#,
    );
    assert_eq!(said, "");
    expect(
        &text,
        r#"
fn main() -> uint {
  %0/h = var "h" : ptr<local, hitobject>
  hit_object.miss %0, uint(0), uint(1), zero<float3>, float(0.0), zero<float3>, float(1.0)
  %1 = hit_object_get.instance_id %0 : uint
  reorder_thread %0, %1, uint(4)
  hit_object.set_record %0, %1
  %2 = hit_object_get.record %0 : uint
  return %2
}
entry raygeneration "main" main
"#,
    );
}

/// The copy still has the old hit after the variable has got a new one.
#[test]
fn a_copy_that_outlives_a_change_stays_a_copy() {
    let changed = |before: &str, inside: &str| {
        settled(&format!(
            r#"
fn main(%0: bool) -> void {{
  %1/h = var "h" : ptr<local, hitobject>
  hit_object.empty %1
  {before}
  loop^9 () {{
    %3/copy = var "copy" : ptr<local, hitobject>
    {inside}
    store %3, %2
    %4 = hit_object_get.is_miss %3 : bool
    reorder_thread %3
    hit_object.set_record %1, uint(3)
    if^8 %4 {{
      break^9
    }} else {{
      break^8
    }}
    continue^9
  }} step () {{
    next^9
  }}
  return
}}
entry raygeneration "main" main
"#
        ))
        .1
    };
    let load = "%2 = load %1 : hitobject";
    assert_eq!(changed("", load), "");
    let refused = "S0001 slag does not support copies of a ray query or a hit object yet\n";
    // The loop would copy the first hit in every round, not the one that the round before has changed.
    assert_eq!(changed(load, ""), refused);
    let later = settled(
        r#"
fn main() -> bool {
  %0/h = var "h" : ptr<local, hitobject>
  %1/copy = var "copy" : ptr<local, hitobject>
  hit_object.empty %0
  %2 = load %0 : hitobject
  store %1, %2
  hit_object.set_record %0, uint(3)
  %3 = hit_object_get.is_miss %1 : bool
  return %3
}
entry raygeneration "main" main
"#,
    );
    assert_eq!(later.1, refused);
}

/// The hit is made in the element. The number of the element is known before.
#[test]
fn an_element_of_an_array_can_take_a_hit() {
    let (text, said) = settled(
        r#"
fn made() -> hitobject {
  %0/hit = var "hit" : ptr<local, hitobject>
  hit_object.empty %0
  %1 = load %0 : hitobject
  return %1
}
fn main(%0/i: uint) -> bool {
  %1/hits = var "hits" : ptr<local, hitobject[2]>
  %2 = bitand %0, uint(1) : uint
  %3 = call made() : hitobject
  %4 = elem_ptr %1, %2 : ptr<local, hitobject>
  store %4, %3
  %5 = elem_ptr %1, %0 : ptr<local, hitobject>
  %6 = hit_object_get.is_empty %5 : bool
  return %6
}
entry raygeneration "main" main
"#,
    );
    assert_eq!(said, "");
    expect(
        &text,
        r#"
fn main(%0/i: uint) -> bool {
  %1/hits = var "hits" : ptr<local, hitobject[2]>
  %2 = bitand %0, uint(1) : uint
  %3/hit = elem_ptr %1, %2 : ptr<local, hitobject>
  hit_object.empty %3
  %4 = elem_ptr %1, %0 : ptr<local, hitobject>
  %5 = hit_object_get.is_empty %4 : bool
  return %5
}
entry raygeneration "main" main
"#,
    );
}
