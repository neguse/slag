//! Cooperative matrices, whose numbers are spread over threads, and the tensors that they are loaded from.

mod common;
use common::*;
use slag_interp::*;
use slag_ir::Mono;

/// Runs `body` with a buffer to write in `%0`, one with these words in `%1`, and the number of the thread in its group in `%2`.
fn program(threads: u32, body: &str) -> String {
    format!(
        "param @out: bytes<rw> in handle
param @in: bytes<ro> in handle
fn main(%2/i: uint sys(SV_GroupIndex 0)) -> void {{
  %0 = load @out : bytes<rw>
  %1 = load @in : bytes<ro>
{body}
  return
}}
entry compute \"main\" main threads {threads} 1 1"
    )
}

/// The same in every order, with waves of 4 threads. The buffer has the numbers from 1 on.
fn in_threads(threads: u32, words: usize, body: &str) -> Out {
    let numbers: Vec<f32> = (1..=64).map(|k| k as f32).collect();
    let binds = [("out", room(words)), ("in", Bind::Buffer(floats(&numbers)))];
    run(&program(threads, body), [1; 3], &binds)
}

fn load(size: &str, first: u32, stride: u32, order: u32) -> String {
    format!(
        "coop_mat_load %1, uint({first}), uint({stride}), int({order}) : coopmat<float, {size}, subgroup>"
    )
}

#[test]
fn the_order_and_the_stride_say_where_the_numbers_are() {
    // A matrix of 3 rows and 2 columns, whose lines are 4 numbers apart.
    let stored = |from: u32, to: u32| {
        let body = format!(
            "  %3 = {}\n  coop_mat_store %0, uint(1), uint(3), int({to}), %3",
            load("3, 2, sum", 2, 4, from)
        );
        in_threads(4, 11, &body).floats("out")
    };
    let rows = [0.0, 3.0, 4.0, 0.0, 7.0, 8.0, 0.0, 11.0, 12.0, 0.0, 0.0];
    assert_eq!(stored(0, 0), rows);
    let turned = [0.0, 3.0, 7.0, 11.0, 4.0, 8.0, 12.0, 0.0, 0.0, 0.0, 0.0];
    assert_eq!(stored(0, 1), turned);
    let columns = [0.0, 3.0, 7.0, 0.0, 4.0, 8.0, 0.0, 5.0, 9.0, 0.0, 0.0];
    assert_eq!(stored(1, 0), columns);
}

#[test]
fn only_the_first_number_counts_the_padding_of_a_layout() {
    // An element of this buffer takes 16 bytes, and SPIR-V counts from the first number on as if it took 4.
    let ir = "param @out: bytes<rw> in handle
param @wide: structured<float, rw, std140> in handle
fn main() -> void {
  %0 = load @out : bytes<rw>
  %1 = load @wide : structured<float, rw, std140>
  %2 = coop_mat_load %1, uint(1), uint(3), int(0) : coopmat<float, 2, 2, sum, subgroup>
  coop_mat_store %0, uint(0), uint(2), int(0), %2
  coop_mat_store %1, uint(3), uint(2), int(0), %2
  return
}
entry compute \"main\" main threads 4 1 1";
    let numbers: Vec<f32> = (0..16).map(|k| k as f32).collect();
    let binds = [("out", room(4)), ("wide", Bind::Buffer(floats(&numbers)))];
    let out = run(ir, [1; 3], &binds);
    assert_eq!(out.floats("out"), [4.0, 5.0, 7.0, 8.0]);
    assert_eq!(out.floats("wide")[11..], [11.0, 4.0, 5.0, 7.0, 8.0]);
}

#[test]
fn each_thread_of_a_wave_holds_its_own_numbers() {
    // Two waves of 4 threads: 15 numbers in 4 places each, of which the last one has none.
    let body = format!(
        "  %3 = {}
  %4 = coop_mat_length %3 : uint
  %5 = elem %3, uint(1) : float
  %6 = cast %5 : uint
  %7 = mul %2, uint(100) : uint
  %8 = mul %4, uint(10000) : uint
  %9 = add %7, %8 : uint
  %10 = add %9, %6 : uint
  %11 = mul %2, uint(4) : uint
  byte_store %0, %11, %10",
        load("3, 5, sum", 0, 5, 0)
    );
    let words = in_threads(8, 8, &body).words("out");
    let own = |t: u32| 40000 + 100 * t + 4 * (t % 4) + 2;
    assert_eq!(words, (0..8).map(own).collect::<Vec<_>>());
}

#[test]
fn a_matrix_can_belong_to_a_group_or_to_one_thread() {
    let length = |scope: &str| {
        let body = format!(
            "  %3 = splat float(1) : coopmat<float, 4, 6, sum, {scope}>
  %4 = coop_mat_length %3 : uint
  %5 = mul %2, uint(4) : uint
  byte_store %0, %5, %4"
        );
        in_threads(8, 8, &body).words("out")[7]
    };
    assert_eq!(length("subgroup"), 6);
    assert_eq!(length("workgroup"), 3);
    assert_eq!(length("invocation"), 24);
    // All threads of the group take part, even if the waves run one after the other.
    let body =
        "  %3 = coop_mat_load %1, uint(0), uint(4), int(0) : coopmat<float, 2, 4, left, workgroup>
  %4 = coop_mat_transpose %3 : coopmat<float, 4, 2, right, workgroup>
  coop_mat_store %0, uint(0), uint(2), int(0), %4";
    let turned = in_threads(8, 8, body).floats("out");
    assert_eq!(turned, [1.0, 5.0, 2.0, 6.0, 3.0, 7.0, 4.0, 8.0]);
}

#[test]
fn products_of_matrices() {
    // (1 2 3 | 4 5 6) times (1 2 | 3 4 | 5 6).
    let body = format!(
        "  %3 = {}
  %4 = {}
  %5 = splat float(0.5) : coopmat<float, 2, 2, sum, subgroup>
  %6 = coop_mat_mul_add %3, %4, %5 : coopmat<float, 2, 2, sum, subgroup>
  coop_mat_store %0, uint(0), uint(2), int(0), %6",
        load("2, 3, left", 0, 3, 0),
        load("3, 2, right", 0, 2, 0),
    );
    let sums = in_threads(4, 4, &body).floats("out");
    assert_eq!(sums, [22.5, 28.5, 49.5, 64.5]);
}

#[test]
fn a_sum_wraps_or_stops_at_the_end_of_its_range() {
    let sum = |saturating: &str, by: i32| {
        let body = format!(
            "  %3 = splat int8_t(100) : coopmat<int8_t, 1, 4, left, subgroup>
  %4 = splat int8_t({by}) : coopmat<int8_t, 4, 1, right, subgroup>
  %5 = splat int16_t(7) : coopmat<int16_t, 1, 1, sum, subgroup>
  %6 = coop_mat_mul_add{saturating} %3, %4, %5 : coopmat<int16_t, 1, 1, sum, subgroup>
  %7 = cast %6 : coopmat<int, 1, 1, sum, subgroup>
  coop_mat_store %0, uint(0), uint(1), int(0), %7"
        );
        in_threads(4, 1, &body).words("out")[0] as i32
    };
    assert_eq!(sum("", 10), 4007);
    assert_eq!(sum(".saturating", 10), 4007);
    assert_eq!(sum("", 100), 40007 - 65536);
    assert_eq!(sum(".saturating", 100), 32767);
    assert_eq!(sum(".saturating", -100), -32768);
}

#[test]
fn sums_of_the_largest_numbers_stop_too() {
    let sum = |ty: &str, x: i128, y: i128, more: i128| {
        let body = format!(
            "  %3 = splat {ty}({x}) : coopmat<{ty}, 1, 4, left, subgroup>
  %4 = splat {ty}({y}) : coopmat<{ty}, 4, 1, right, subgroup>
  %5 = splat {ty}({more}) : coopmat<{ty}, 1, 1, sum, subgroup>
  %6 = coop_mat_mul_add.saturating %3, %4, %5 : coopmat<{ty}, 1, 1, sum, subgroup>
  %7 = elem %6, int(0) : {ty}
  %8 = bitcast %7 : uint2
  %9 = elem %8, int(0) : uint
  %10 = elem %8, int(1) : uint
  %11 = splat %9 : coopmat<uint, 1, 1, sum, subgroup>
  %12 = splat %10 : coopmat<uint, 1, 1, sum, subgroup>
  coop_mat_store %0, uint(0), uint(1), int(0), %11
  coop_mat_store %0, uint(1), uint(1), int(0), %12"
        );
        let words = in_threads(1, 2, &body).words("out");
        words[0] as u64 | (words[1] as u64) << 32
    };
    let (least, most) = (i64::MIN as i128, i64::MAX as i128);
    assert_eq!(sum("int64_t", least, least, 0), i64::MAX as u64);
    assert_eq!(sum("int64_t", least, most, 0), i64::MIN as u64);
    assert_eq!(sum("int64_t", least, 1, most) as i64, i64::MIN);
    assert_eq!(sum("int64_t", 1, 3, -20) as i64, -8);
    assert_eq!(
        sum("uint64_t", u64::MAX as i128, u64::MAX as i128, 0),
        u64::MAX
    );
    assert_eq!(sum("uint64_t", 1 << 32, 1 << 29, 5), (1 << 63) + 5);
}

#[test]
fn any_thread_can_ask_for_any_number_of_its_matrix() {
    let body = format!(
        "  %3 = {}
  %4 = coop_mat_place %3, uint(1) : uint2
  %5 = elem %4, int(0) : uint
  %6 = elem %4, int(1) : uint
  %7 = sub uint(1), %5 : uint
  %8 = sub uint(3), %6 : uint
  %9 = coop_mat_elem %3, %7, %8 : float
  %10 = mul %2, uint(4) : uint
  byte_store %0, %10, %9",
        load("2, 4, sum", 0, 4, 0)
    );
    // The second numbers of the threads are 2, 4, 6 and 8, and these are opposite to them.
    assert_eq!(in_threads(4, 4, &body).floats("out"), [7.0, 5.0, 3.0, 1.0]);
}

#[test]
fn a_matrix_that_some_threads_do_not_calculate_is_reported() {
    let body = format!(
        "  %3 = {}
  %4 = lt %2, uint(3) : bool
  if^4 %4 {{
    %5 = coop_mat_transpose %3 : coopmat<float, 2, 2, right, subgroup>
    break^4
  }} else {{
    break^4
  }}",
        load("2, 2, sum", 0, 2, 0)
    );
    let out = in_threads(4, 1, &body);
    let events: Vec<Event> = out.report.events.iter().map(|e| e.event).collect();
    assert_eq!(events, [Event::Undefined]);
}

#[test]
fn waves_that_do_not_fill_a_group_are_refused() {
    let ir = program(6, &format!("  %3 = {}", load("2, 2, sum", 0, 2, 0)));
    let binds = [("out", room(1)), ("in", room(8))];
    let run = |wave| {
        let options = Options {
            wave,
            ..Options::default()
        };
        run_as::<Mono>(&ir, [1; 3], &binds, &options)
    };
    let Err(Fault::Diag(found)) = run(4).map(|_| ()) else {
        panic!("a group of 6 threads has waves of 4");
    };
    assert!(found[0].message.contains("6 threads"), "{found:?}");
    // One wave can be as large as the group, or larger.
    assert!(run(6).is_ok() && run(32).is_ok());
}

/// What a matrix of 2 rows and 4 columns gets from the numbers 1, 2, and so on, with this layout in `%5` and perhaps a view in `%6`.
///
/// Numbers that the view leaves out stay 99.
fn tensor(shape: &str, operands: &str) -> (Vec<f32>, Vec<Event>) {
    let body = format!(
        "{shape}
  %7 = splat float(99) : coopmat<float, 2, 4, sum, subgroup>
  %8 = tensor_load %1, uint(0), %7, {operands} : coopmat<float, 2, 4, sum, subgroup>
  coop_mat_store %0, uint(0), uint(4), int(0), %8"
    );
    let out = in_threads(4, 8, &body);
    let events = out.report.events.iter().map(|e| e.event).collect();
    (out.floats("out"), events)
}

#[test]
fn a_layout_says_which_part_of_a_tensor_is_meant() {
    let of = |shape: &str| {
        let (numbers, events) = tensor(shape, "%5");
        assert_eq!(events, []);
        numbers
    };
    let ty = "tensor_layout<2, undefined>";
    let first = format!(
        "  %3 = tensor_new : {ty}
  %4 = tensor_set.dimension %3, uint(4), uint(4) : {ty}"
    );
    let slice = of(&format!(
        "{first}\n  %5 = tensor_set.slice %4, uint(1), uint(2), uint(0), uint(4) : {ty}"
    ));
    assert_eq!(slice, [5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0]);
    let stride = of(&format!(
        "{first}\n  %5 = tensor_set.stride %4, uint(8), uint(2) : {ty}"
    ));
    assert_eq!(stride, [1.0, 3.0, 5.0, 7.0, 9.0, 11.0, 13.0, 15.0]);
    // The numbers of a block all come from its one place.
    let blocks = of(&format!(
        "  %3 = tensor_new : {ty}
  %4 = tensor_set.block_size %3, uint(1), uint(2) : {ty}
  %5 = tensor_set.dimension %4, uint(2), uint(4) : {ty}"
    ));
    assert_eq!(blocks, [1.0, 1.0, 2.0, 2.0, 3.0, 3.0, 4.0, 4.0]);
}

#[test]
fn a_layout_says_what_lies_outside() {
    // Two numbers before the four of the tensor, and two behind them.
    let of = |clamp: &str| {
        let ty = format!("tensor_layout<1, {clamp}>");
        tensor(
            &format!(
                "  %3 = tensor_new : {ty}
  %4 = tensor_set.clamp_value %3, uint(1056964608) : {ty}
  %9 = tensor_set.dimension %4, uint(4) : {ty}
  %5 = tensor_set.slice %9, uint(4294967294), uint(8) : {ty}"
            ),
            "%5",
        )
    };
    let half = [0.5, 0.5, 1.0, 2.0, 3.0, 4.0, 0.5, 0.5].to_vec();
    assert_eq!(of("constant"), (half.clone(), vec![]));
    assert_eq!(of("undefined").0, half);
    assert!(of("undefined").1.contains(&Event::Undefined));
    let edge = [1.0, 1.0, 1.0, 2.0, 3.0, 4.0, 4.0, 4.0].to_vec();
    assert_eq!(of("edge"), (edge, vec![]));
    let repeat = [3.0, 4.0, 1.0, 2.0, 3.0, 4.0, 1.0, 2.0].to_vec();
    assert_eq!(of("repeat"), (repeat, vec![]));
    let mirror = [3.0, 2.0, 1.0, 2.0, 3.0, 4.0, 3.0, 2.0].to_vec();
    assert_eq!(of("mirror"), (mirror, vec![]));
}

#[test]
fn a_view_reads_a_tensor_in_another_way() {
    let of = |sizes: [u32; 2], ty: &str, view: &str| {
        let shape = format!(
            "  %3 = tensor_new : tensor_layout<2, undefined>
  %5 = tensor_set.dimension %3, uint({}), uint({}) : tensor_layout<2, undefined>
  %4 = tensor_new : {ty}
  {view} : {ty}",
            sizes[0], sizes[1]
        );
        let (numbers, events) = tensor(&shape, "%5, %6");
        assert_eq!(events, []);
        numbers
    };
    let all = "%6 = tensor_set.clip %4, uint(0), uint(2), uint(0), uint(4)";
    let turned = of([4, 2], "tensor_view<2, 1, 0>", all);
    assert_eq!(turned, [1.0, 3.0, 5.0, 7.0, 2.0, 4.0, 6.0, 8.0]);
    let sized = of(
        [4, 4],
        "tensor_view<2, 0, 1, sized>",
        "%9 = tensor_set.dimension %4, uint(2), uint(4) : tensor_view<2, 0, 1, sized>
  %6 = tensor_set.stride %9, uint(8), uint(1)",
    );
    assert_eq!(sized, [1.0, 2.0, 3.0, 4.0, 9.0, 10.0, 11.0, 12.0]);
    let part = "%6 = tensor_set.clip %4, uint(1), uint(1), uint(1), uint(2)";
    let clipped = of([4, 4], "tensor_view<2, 0, 1>", part);
    assert_eq!(clipped, [99.0, 99.0, 99.0, 99.0, 99.0, 1.0, 2.0, 99.0]);
}

#[test]
fn a_store_leaves_out_what_lies_outside() {
    let ty = "tensor_layout<1, repeat>";
    let store = |ty: &str| {
        let body = format!(
            "  %3 = tensor_new : {ty}
  %4 = tensor_set.dimension %3, uint(5) : {ty}
  %5 = tensor_set.slice %4, uint(3), uint(4) : {ty}
  %6 = {}
  tensor_store %0, uint(1), %6, %5",
            load("1, 4, sum", 0, 4, 0)
        );
        in_threads(4, 8, &body).floats("out")
    };
    assert_eq!(
        store("tensor_layout<1, constant>"),
        [0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 0.0, 0.0]
    );
    assert_eq!(store(ty), [0.0, 3.0, 4.0, 0.0, 1.0, 2.0, 0.0, 0.0]);
}

#[test]
fn a_block_of_a_tensor_is_found_for_code_that_reads_it() {
    // Blocks of 2 rows and 4 columns in a tensor with 4 rows and 8 columns.
    let ty = "tensor_layout<2, constant>";
    let place = |row: u32, column: u32| {
        let body = format!(
            "  %3 = tensor_new : {ty}
  %4 = tensor_set.block_size %3, uint(2), uint(4) : {ty}
  %5 = tensor_set.dimension %4, uint(4), uint(8) : {ty}
  %6 = tensor_set.slice %5, uint(0), uint(5), uint(0), uint(8) : {ty}
  %7, %8, %9, %10, %11 = tensor_place %6, uint({row}), uint({column}), uint(8) : uint, uint, uint[2], uint[2], float
  byte_store %0, uint(0), %7
  byte_store %0, uint(4), %8
  byte_store %0, uint(8), %9
  byte_store %0, uint(16), %10"
        );
        in_threads(1, 6, &body).words("out")
    };
    // The block, whether there is one, the number of the block in each dimension, and the place within it.
    assert_eq!(place(0, 3), [0, 0, 0, 0, 0, 3]);
    assert_eq!(place(1, 6), [1, 0, 0, 1, 1, 2]);
    assert_eq!(place(3, 5), [3, 0, 1, 1, 1, 1]);
    assert_eq!(place(4, 0), [0, 1, 0, 0, 0, 0]);
}
