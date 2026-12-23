//! Cooperative vectors and memory.

mod common;
use common::*;
use slag_interp::*;
use slag_ir::Mono;

/// Runs `body` with a buffer to write in `%0` and one with these bytes in `%1`.
fn with_matrix(matrix: Vec<u8>, threads: u32, body: &str) -> Out {
    let ir = format!(
        "param @out: bytes<rw> in handle
param @matrix: bytes<ro> in handle
fn main() -> void {{
  %0 = load @out : bytes<rw>
  %1 = load @matrix : bytes<ro>
{body}
  return
}}
entry compute \"main\" main threads {threads} 1 1"
    );
    let binds = [("out", room(8)), ("matrix", Bind::Buffer(matrix))];
    run_as::<Mono>(&ir, [1; 3], &binds, &Options::default()).unwrap()
}

/// The product of a matrix of two rows and three columns with (1, 10, 100). `form` is the order, whether it is transposed, and the stride.
fn product(matrix: Vec<u8>, kind: &str, form: &str) -> Vec<f32> {
    let body = format!(
        "  %2 = coop_mul const<coopvec<float, 3>>{{float(1), float(10), float(100)}}, int(3), %1, int(4), {kind}, uint(3), {form} : coopvec<float, 2>
  coop_store %0, int(4), %2"
    );
    let out = with_matrix(matrix, 1, &body);
    assert!(out.report.events.is_empty(), "{:?}", out.report.events);
    out.floats("out")[1..3].to_vec()
}

#[test]
fn the_order_and_the_stride_say_where_a_number_of_a_matrix_is() {
    // Behind the first word, each line of three numbers takes four.
    let numbers: Vec<f32> = (0..13).map(|k| k as f32).collect();
    let rows = vec![321.0, 765.0];
    let columns = vec![951.0, 1062.0];
    let at = |form: &str| product(floats(&numbers), "int(3)", form);
    assert_eq!(at("int(0), false, uint(16)"), rows);
    assert_eq!(at("int(1), true, uint(16)"), rows);
    assert_eq!(at("int(1), false, uint(16)"), columns);
    assert_eq!(at("int(0), true, uint(16)"), columns);
    // What a device orders for itself has rows here, and the stride says nothing about them.
    assert_eq!(at("int(2), false, uint(16)"), [321.0, 654.0]);
    assert_eq!(at("int(3), false, uint(0)"), [321.0, 654.0]);
    assert_eq!(at("int(3), true, uint(0)"), [531.0, 642.0]);
}

#[test]
fn the_kind_says_what_the_bytes_of_a_matrix_are() {
    let form = "int(0), false, uint(3)";
    let bytes = vec![0, 0, 0, 0, 1, 2, 255, 0x40, 0x3c, 0xc0];
    assert_eq!(product(bytes.clone(), "int(5)", form), [-79.0, -5736.0]);
    assert_eq!(product(bytes.clone(), "int(10)", form), [25521.0, 19864.0]);
    // As floats of eight bits, 0x40 is 2, 0x3c is 1.5 and 0xc0 is -2.
    let small = vec![0, 0, 0, 0, 0x40, 0x3c, 0xc0, 0x3c, 0x40, 0x3c];
    assert_eq!(product(small, "int(0)", form), [-183.0, 171.5]);
}

#[test]
fn an_element_of_the_input_can_hold_four_numbers() {
    let product = |kind: u32| {
        let body = format!(
            "  %2 = coop_mul const<coopvec<uint, 2>>{{uint(4278387201), uint(5)}}, int({kind}), %1, int(0), int(3), uint(5), int(0), false, uint(0), %1, int(0), int(3) : coopvec<int, 1>
  coop_store %0, int(0), %2"
        );
        with_matrix(floats(&[1.0, 10.0, 100.0, 1000.0, 10000.0]), 1, &body).words("out")[0] as i32
    };
    // The bytes are 1, 2, 3, 255 and 5, and the last operand adds one.
    assert_eq!(product(9), 1 + 20 + 300 - 1000 + 50000 + 1);
    assert_eq!(product(14), 1 + 20 + 300 + 255000 + 50000 + 1);
}

#[test]
fn threads_that_add_to_the_same_number_lose_nothing() {
    let out = with_matrix(
        vec![],
        4,
        "  %2 = splat int(3) : coopvec<int, 2>
  coop_outer_product %0, int(0), %2, const<coopvec<int, 2>>{int(1), int(-2)}, int(6), int(1), uint(6)
  coop_reduce_sum %0, int(16), %2",
    );
    let halves: Vec<i16> = out.bytes("out")[..10]
        .chunks(2)
        .map(|b| i16::from_le_bytes([b[0], b[1]]))
        .collect();
    assert_eq!(halves, [12, 12, 0, -24, -24]);
    assert_eq!(out.words("out")[4..6], [12, 12]);
}

#[test]
fn what_lies_outside_is_reported() {
    let out = with_matrix(
        floats(&[1.0, 2.0]),
        1,
        "  %2 = coop_mul const<coopvec<float, 3>>{float(1), float(1), float(1)}, int(3), %1, int(0), int(3), uint(3), int(0), false, uint(16) : coopvec<float, 1>
  coop_store %0, int(-4), %2",
    );
    let events: Vec<Event> = out.report.events.iter().map(|e| e.event).collect();
    assert_eq!(events, [Event::ReadOutside, Event::WriteOutside]);
    assert_eq!(out.words("out"), [0; 8]);
}
