//! Pointers to places that have no address as a number.

mod common;

use common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_passes::*;

/// Runs the pass on one function and gives the simplest form of the result, or the numbers of the errors.
fn followed(text: &str) -> Result<String, Vec<String>> {
    followed_on(false, text)
}

fn followed_on(has_addresses: bool, text: &str) -> Result<String, Vec<String>> {
    let (mut m, names) = read(text);
    assert!(pointers::are_needed(&m));
    let mut diags = Diags::new();
    let order = calls::callees_first(&m, &names, &mut diags).unwrap();
    pointers::follow(&mut m, &order, has_addresses, &mut diags);
    if diags.errors() > 0 {
        return Err(diags.iter().map(|d| d.code.to_string()).collect());
    }
    let problems = verify(&m, &names);
    assert!(problems.is_empty(), "{problems:#?}\n{}", print(&m, &names));
    let (mut t, funcs) = split(&mut m);
    for &f in &order {
        clean(&mut funcs[f].body, &mut t);
    }
    Ok(print(&compact::compact::<_, Mono>(&m, &order), &names).to_string())
}

const BUFFERS: &str = "
struct Item { count: int, all: int[4] }
param @items: structured<$Item, rw> in handle
param @out: structured<int, rw> in handle
param @two: structured<int, rw>[2] in handle
param @device: ptr<device, int> in uniform
static @shared: int[16] in shared
";

fn in_buffers(body: &str) -> Result<String, Vec<String>> {
    let text = format!(
        "{BUFFERS}fn main(%0/i: uint) -> void {{\n{body}}}\nentry compute \"main\" main threads 1 1 1\n"
    );
    followed(&text).map(|t| t[t.find("fn main").unwrap()..].to_string())
}

/// A step moves the index of the innermost array. A pointer to a place is not null.
#[test]
fn a_step_changes_the_index() {
    let new = in_buffers(
        "
  %1 = load @items : structured<$Item, rw>
  %2 = buf_ptr %1, %0 : ptr<storage, $Item>
  %3 = field_ptr.1 %2 : ptr<storage, int[4]>
  %4 = elem_ptr %3, int(1) : ptr<storage, int>
  %5 = ptr_cast %4 : ptr<device, int>
  %6 = ptr_offset %5, int(-1) : ptr<device, int>
  store %6, int(7)
  %7 = ptr_cast %2 : ptr<device, $Item>
  %8 = ptr_offset %7, int(3) : ptr<device, $Item>
  %9 = field_ptr.0 %8 : ptr<device, int>
  %10 = ptr_to_int %9 : uint64_t
  %11 = ne %10, uint64_t(0) : bool
  %12 = cast %11 : int
  store %9, %12
  return
",
    );
    expect(
        &new.unwrap(),
        r#"
        fn main(%0/i: uint) -> void {
          %1 = load @items : structured<$Item, rw, target>
          %2 = buf_ptr %1, %0 : ptr<storage, $Item>
          %3 = field_ptr.1 %2 : ptr<storage, int[4]>
          %4 = elem_ptr %3, uint(0) : ptr<storage, int>
          store %4, int(7)
          %5 = add %0, uint(3) : uint
          %6 = buf_ptr %1, %5 : ptr<storage, $Item>
          %7 = field_ptr.0 %6 : ptr<storage, int>
          store %7, int(1)
          return
        }
        entry compute "main" main threads 1 1 1
        "#,
    );
}

#[test]
fn a_loop_passes_on_the_index() {
    let new = in_buffers(
        "
  %1 = elem_ptr @shared, int(0) : ptr<shared, int>
  %2 = ptr_offset %1, int(8) : ptr<shared, int>
  loop^1 (%3: ptr<shared, int> = %1) {
    %4 = ptr_to_int %3 : uint64_t
    %5 = ptr_to_int %2 : uint64_t
    %6 = lt %4, %5 : bool
    if^2 %6 {
      break^2
    } else {
      break^1
    }
    store %3, int(1)
    continue^1
  } step () {
    %7 = ptr_offset %3, int(1) : ptr<shared, int>
    next^1 %7
  }
  return
",
    );
    expect(
        &new.unwrap(),
        r#"
        fn main(%0/i: uint) -> void {
          loop^0 (%1: uint = uint(0)) {
            %2 = elem_ptr @shared, %1 : ptr<shared, int>
            %3 = lt %1, uint(8) : bool
            if^3 %3 {
              break^3
            } else {
              break^0
            }
            store %2, int(1)
            continue^0
          } step () {
            %4 = add %1, uint(1) : uint
            next^0 %4
          }
          return
        }
        entry compute "main" main threads 1 1 1
        "#,
    );
}

/// The array of buffers and the buffer have an index each.
#[test]
fn a_choice_between_elements_chooses_the_indices() {
    let new = in_buffers(
        "
  %1 = eq %0, uint(0) : bool
  %2 = elem_ptr @two, uint(0) : ptr<handle, structured<int, rw>>
  %3 = load %2 : structured<int, rw>
  %4 = buf_ptr %3, uint(5) : ptr<storage, int>
  %5 = ptr_cast %4 : ptr<device, int>
  %6 = if^1 %1 : ptr<device, int> {
    %7 = elem_ptr @two, %0 : ptr<handle, structured<int, rw>>
    %8 = load %7 : structured<int, rw>
    %9 = buf_ptr %8, uint(6) : ptr<storage, int>
    %10 = ptr_cast %9 : ptr<device, int>
    break^1 %10
  } else {
    break^1 %5
  }
  %11 = select %1, %5, %6 : ptr<device, int>
  store %11, int(1)
  return
",
    );
    expect(
        &new.unwrap(),
        r#"
        fn main(%0/i: uint) -> void {
          %1 = eq %0, uint(0) : bool
          %2 = select %1, %0, uint(0) : uint
          %3 = select %1, uint(6), uint(5) : uint
          %4 = select %1, uint(0), %2 : uint
          %5 = select %1, uint(5), %3 : uint
          %6 = elem_ptr @two, %4 : ptr<handle, structured<int, rw, target>>
          %7 = load %6 : structured<int, rw, target>
          %8 = buf_ptr %7, %5 : ptr<storage, int>
          store %8, int(1)
          return
        }
        entry compute "main" main threads 1 1 1
        "#,
    );
}

#[test]
fn a_pointer_that_leads_to_several_places_is_reported() {
    let choice = |other: &str| {
        in_buffers(&format!(
            "
  %1 = eq %0, uint(0) : bool
  %2 = elem_ptr @shared, uint(0) : ptr<shared, int>
  %3 = ptr_cast %2 : ptr<device, int>
  {other}
  %6 = select %1, %3, %5 : ptr<device, int>
  store %6, int(1)
  return
"
        ))
    };
    let device = choice("%5 = load @device : ptr<device, int>");
    assert_eq!(device, Err(vec!["E58003".to_string()]));
    let buffer = choice(
        "%4 = load @out : structured<int, rw>
         %7 = buf_ptr %4, %0 : ptr<storage, int>
         %5 = ptr_cast %7 : ptr<device, int>",
    );
    assert_eq!(buffer, Err(vec!["S0001".to_string()]));
}

/// Nothing that is made of such a pointer can be right, so the first report is enough.
#[test]
fn a_mixed_pointer_is_reported_once() {
    let new = in_buffers(
        "
  %1 = eq %0, uint(0) : bool
  %2 = load @out : structured<int, rw>
  %3 = buf_ptr %2, %0 : ptr<storage, int>
  %4 = ptr_cast %3 : ptr<device, int>
  %5 = if^1 %1 : ptr<device, int> {
    %6 = load @device : ptr<device, int>
    break^1 %6
  } else {
    break^1 %4
  }
  %7 = load %5 : int
  store %5, %7
  return
",
    );
    assert_eq!(new, Err(vec!["E58003".to_string()]));
}

/// The variable is gone when the loop has ended, so its address means nothing there.
#[test]
fn an_address_does_not_leave_the_block_of_its_variable() {
    let new = in_buffers(
        "
  %1 = block^1 : ptr<device, int> {
    %2 = var \"x\" : ptr<local, int>
    %3 = ptr_cast %2 : ptr<device, int>
    break^1 %3
  }
  store %1, int(1)
  return
",
    );
    assert_eq!(new, Err(vec!["S0001".to_string()]));
}

#[test]
fn a_step_from_a_single_variable_is_reported() {
    let new = in_buffers(
        "
  %1 = load @items : structured<$Item, rw>
  %2 = buf_ptr %1, %0 : ptr<storage, $Item>
  %3 = field_ptr.0 %2 : ptr<storage, int>
  %4 = ptr_cast %3 : ptr<device, int>
  %5 = ptr_offset %4, int(1) : ptr<device, int>
  store %5, int(1)
  return
",
    );
    assert_eq!(new, Err(vec!["S0001".to_string()]));
}

/// The variable has no place for something of another type. Its address can still lead there, if the target has one.
#[test]
fn another_type_needs_an_address() {
    let body = "
  %1 = elem_ptr @shared, %0 : ptr<shared, int>
  %2 = ptr_cast %1 : ptr<shared, uint16_t>
  %3 = ptr_offset %2, int(1) : ptr<shared, uint16_t>
  store %1, int(65536)
  %4 = load %3 : uint16_t
  %5 = ptr_cast %1 : ptr<shared, int>
  %6 = ptr_offset %5, int(1) : ptr<shared, int>
  %7 = cast %4 : int
  store %6, %7
  return
";
    let text = format!(
        "{BUFFERS}fn main(%0/i: uint) -> void {{\n{body}}}\nentry compute \"main\" main threads 1 1 1\n"
    );
    assert_eq!(followed(&text).unwrap_err(), ["S0001"]);
    let new = followed_on(true, &text).unwrap();
    expect(
        &new[new.find("fn main").unwrap()..],
        r#"
        fn main(%0/i: uint) -> void {
          %1 = elem_ptr @shared, %0 : ptr<shared, int>
          %2 = ptr_cast %1 : ptr<shared, uint16_t>
          %3 = ptr_offset %2, int(1) : ptr<shared, uint16_t>
          store %1, int(65536)
          %4 = load %3 : uint16_t
          %5 = add %0, uint(1) : uint
          %6 = elem_ptr @shared, %5 : ptr<shared, int>
          %7 = cast %4 : int
          store %6, %7
          return
        }
        entry compute "main" main threads 1 1 1
        "#,
    );
}
