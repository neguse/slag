//! Operations over waves and squares of four threads, and `printf`.

use crate::common::*;
use slag_interp::*;
use slag_ir::Mono;

/// Runs an instruction on `%2`, a number for each of 8 threads in waves of 4, in threads whose bit in `mask` is set. The others keep 7777.
///
/// `%2` is the thread number times 3 plus 1 and `%3` whether it is a multiple of 4.
fn in_waves(mask: u32, ty: &str, inst: &str) -> Vec<u32> {
    let width = ty
        .chars()
        .last()
        .and_then(|c| c.to_digit(10))
        .unwrap_or(1)
        .min(4);
    let word = if width == 1 {
        "uint".to_string()
    } else {
        format!("uint{width}")
    };
    let ir = format!(
        "param @out: bytes<rw> in handle
fn main(%0/i: uint sys(SV_GroupIndex 0)) -> void {{
  %1 = mul %0, uint(3) : uint
  %2 = add %1, uint(1) : uint
  %3 = bitand %2, uint(3) : uint
  %4 = eq %3, uint(0) : bool
  %5 = cast %2 : float
  %6 = load @out : bytes<rw>
  %7 = mul %0, uint({}) : uint
  %8 = shr uint({mask}), %0 : uint
  %9 = bitand %8, uint(1) : uint
  %10 = ne %9, uint(0) : bool
  if^10 %10 {{
    %11 = {inst} : {ty}
    %12 = cast %11 : {word}
    byte_store %6, %7, %12
    break^10
  }} else {{
    break^10
  }}
  return
}}
entry compute \"main\" main threads 8 1 1",
        width * 4
    );
    run(
        &ir,
        [1; 3],
        &[("out", words(&vec![7777; 8 * width as usize]))],
    )
    .words("out")
}

/// The values are 1 4 7 10 | 13 16 19 22.
#[test]
fn reductions_and_prefixes() {
    let all = |inst| in_waves(0xff, "uint", inst);
    let some = |inst| in_waves(0b1101_1010, "uint", inst);
    let x = 7777;
    assert_eq!(all("wave.sum %2"), [22, 22, 22, 22, 70, 70, 70, 70]);
    assert_eq!(some("wave.sum %2"), [x, 14, x, 14, 54, x, 54, 54]);
    assert_eq!(all("wave.product %2")[..4], [280; 4]);
    assert_eq!(some("wave.min %2"), [x, 4, x, 4, 13, x, 13, 13]);
    assert_eq!(all("wave.max %2"), [10, 10, 10, 10, 22, 22, 22, 22]);
    assert_eq!(all("wave.and %2")[4..], [0; 4]);
    assert_eq!(all("wave.or %2")[..4], [15; 4]);
    assert_eq!(all("wave.xor %2")[..4], [1 ^ 4 ^ 7 ^ 10; 4]);
    assert_eq!(all("wave.prefix_sum %2"), [0, 1, 5, 12, 0, 13, 29, 48]);
    assert_eq!(some("wave.prefix_sum %2"), [x, 0, x, 4, 0, x, 13, 32]);
    assert_eq!(all("wave.prefix_product %2")[..4], [1, 1, 4, 28]);
    assert_eq!(all("wave.prefix_min %2")[..4], [u32::MAX, 1, 1, 1]);
    assert_eq!(all("wave.prefix_max %2")[..4], [0, 1, 4, 7]);
    assert_eq!(all("wave.prefix_and %2")[..4], [u32::MAX, 1, 0, 0]);
    assert_eq!(all("wave.prefix_or %2")[..4], [0, 1, 5, 7]);
    assert_eq!(all("wave.prefix_xor %2")[..4], [0, 1, 5, 2]);
    assert_eq!(in_waves(0xff, "float", "wave.sum %5")[..4], [22; 4]);
    assert_eq!(
        in_waves(0xff, "float", "wave.prefix_min %5")[..2],
        [u32::MAX, 1]
    );
    assert_eq!(in_waves(0xff, "float", "wave.prefix_max %5")[..2], [0, 1]);
}

/// The values are 1 4 7 10 | 13 16 19 22.
#[test]
fn some_threads_of_a_wave() {
    let all = |inst| in_waves(0xff, "uint", inst);
    let some = |inst| in_waves(0b1101_1010, "uint", inst);
    let x = 7777;
    // Only the first and the third thread of each wave are in the set.
    let first = |inst: &str| {
        let set = "const<uint4>{uint(5), uint(0), uint(0), uint(0)}";
        in_waves(0xff, "uint", &inst.replace("SET", set))
    };
    assert_eq!(first("wave.sum %2, SET")[..4], [8; 4]);
    assert_eq!(
        first("wave.prefix_sum %2, SET"),
        [0, 1, 1, 8, 0, 13, 13, 32]
    );
    assert_eq!(first("wave.inclusive_sum %2, SET")[..4], [1, 1, 8, 8]);
    assert_eq!(first("wave.prefix_count_true %4, SET")[..4], [0, 0, 0, 0]);
    // Clusters of two threads.
    assert_eq!(all("wave.sum %2, uint(2)"), [5, 5, 17, 17, 29, 29, 41, 41]);
    assert_eq!(some("wave.max %2, uint(2)"), [x, 4, x, 10, 13, x, 22, 22]);
    assert_eq!(all("wave.inclusive_product %2")[..4], [1, 4, 28, 280]);
    assert_eq!(some("wave.inclusive_min %2")[4..], [13, x, 13, 13]);
    assert_eq!(all("wave.inclusive_xor %2")[..4], [1, 5, 2, 8]);
    assert_eq!(
        all("wave.rotate %2, uint(1)"),
        [4, 7, 10, 1, 16, 19, 22, 13]
    );
    assert_eq!(all("wave.rotate %2, uint(7)")[..4], [10, 1, 4, 7]);
    assert_eq!(
        all("wave.rotate %2, uint(3), uint(2)"),
        [4, 1, 10, 7, 16, 13, 22, 19]
    );
}

#[test]
fn questions_about_a_wave() {
    let all = |ty, inst| in_waves(0xff, ty, inst);
    let some = |ty, inst| in_waves(0b1101_1010, ty, inst);
    let x = 7777;
    assert_eq!(all("bool", "wave.is_first_lane"), [1, 0, 0, 0, 1, 0, 0, 0]);
    assert_eq!(some("bool", "wave.is_first_lane"), [x, 1, x, 0, 1, x, 0, 0]);
    assert_eq!(some("uint", "wave.lane_count"), [x, 4, x, 4, 4, x, 4, 4]);
    assert_eq!(all("uint", "wave.lane_index"), [0, 1, 2, 3, 0, 1, 2, 3]);
    // Threads 1 and 5 have a multiple of four.
    assert_eq!(all("bool", "wave.any_true %4"), [1; 8]);
    assert_eq!(some("bool", "wave.any_true %4"), [x, 1, x, 1, 0, x, 0, 0]);
    assert_eq!(all("bool", "wave.all_true %4"), [0; 8]);
    assert_eq!(all("uint", "wave.count_true %4"), [1; 8]);
    assert_eq!(
        all("uint", "wave.prefix_count_true %4"),
        [0, 0, 1, 1, 0, 0, 1, 1]
    );
    assert_eq!(all("bool", "wave.all_equal %3"), [0; 8]);
    assert_eq!(all("bool", "wave.all_equal uint(5)"), [1; 8]);
    assert_eq!(some("uint4", "wave.ballot true")[4..8], [0b1010, 0, 0, 0]);
    assert_eq!(some("uint4", "wave.ballot true")[16..20], [0b1101, 0, 0, 0]);
    assert_eq!(
        all("uint", "wave.read_first %2"),
        [1, 1, 1, 1, 13, 13, 13, 13]
    );
    assert_eq!(
        some("uint", "wave.read_first %2"),
        [x, 4, x, 4, 13, x, 13, 13]
    );
    assert_eq!(
        all("uint", "wave.read_lane %2, uint(2)"),
        [7, 7, 7, 7, 19, 19, 19, 19]
    );
    assert_eq!(all("uint", "wave.shuffle %2, %3")[..4], [4, 1, 10, 7]);
    // The numbers modulo 4 are 1 0 3 2, so threads never match unless the value is constant.
    let same = all("uint4", "wave.match %3");
    assert_eq!([same[0], same[4], same[8], same[12]], [1, 2, 4, 8]);
    assert_eq!(some("uint4", "wave.match uint(0)")[4..8], [0b1010, 0, 0, 0]);
}

#[test]
fn squares_of_four() {
    let all = |ty, inst| in_waves(0xff, ty, inst);
    assert_eq!(
        all("uint", "wave.quad_read_x %2"),
        [4, 1, 10, 7, 16, 13, 22, 19]
    );
    assert_eq!(
        all("uint", "wave.quad_read_y %2"),
        [7, 10, 1, 4, 19, 22, 13, 16]
    );
    assert_eq!(
        all("uint", "wave.quad_read_diagonal %2"),
        [10, 7, 4, 1, 22, 19, 16, 13]
    );
    assert_eq!(
        all("uint", "wave.quad_read_lane %2, uint(3)"),
        [10, 10, 10, 10, 22, 22, 22, 22]
    );
    assert_eq!(all("bool", "wave.quad_any %4"), [1; 8]);
    assert_eq!(all("bool", "wave.quad_all %4"), [0; 8]);
    assert_eq!(all("float", "ddx %5"), [3; 8]);
    assert_eq!(all("float", "ddy.fine %5"), [6; 8]);
    assert_eq!(all("float", "fwidth %5"), [9; 8]);
}

/// What such a thread is compared with is left over from something else, and no target says what comes out.
#[test]
fn a_derivative_without_its_neighbour_is_reported() {
    let times = |condition: &str, op: &str| {
        let ir = format!(
            "param @out: bytes<rw> in handle
fn main(%0/i: uint sys(SV_GroupIndex 0)) -> void {{
  %1 = cast %0 : float
  %2 = {condition}
  if^1 %2 {{
    %3 = {op} %1 : float
    %4 = load @out : bytes<rw>
    %5 = mul %0, uint(4) : uint
    byte_store %4, %5, %3
    break^1
  }} else {{
    break^1
  }}
  return
}}
entry compute \"main\" main threads 4 1 1"
        );
        let out = run(&ir, [1; 3], &[("out", room(4))]);
        (out.floats("out"), out.report.times(Event::Undefined))
    };
    // Everybody comes here.
    let all = "lt %0, uint(4) : bool";
    assert_eq!(times(all, "ddx.fine"), (vec![1.0; 4], 0));
    // Only the first two do, who are neighbours in one direction.
    let half = "lt %0, uint(2) : bool";
    assert_eq!(times(half, "ddx.fine"), (vec![1.0, 1.0, 0.0, 0.0], 0));
    assert_eq!(times(half, "ddx.coarse"), (vec![1.0, 1.0, 0.0, 0.0], 0));
    assert_eq!(times(half, "ddy.fine"), (vec![2.0, 2.0, 0.0, 0.0], 2));
    assert_eq!(times(half, "fwidth.fine"), (vec![3.0, 3.0, 0.0, 0.0], 2));
    // The other two compare themselves with these when the derivative is coarse.
    let rest = "ge %0, uint(2) : bool";
    assert_eq!(times(rest, "ddx.fine"), (vec![0.0, 0.0, 1.0, 1.0], 0));
    assert_eq!(times(rest, "ddx.coarse"), (vec![0.0, 0.0, 1.0, 1.0], 2));
}

#[test]
fn derivatives_are_coarse_or_fine() {
    let ir = "param @out: bytes<rw> in handle
param @in: structured<float, ro, c> in handle
fn main(%0/i: uint sys(SV_GroupIndex 0)) -> void {
  %1 = load @in : structured<float, ro, c>
  %2 = buf_ptr %1, %0 : ptr<storage, float>
  %3 = load %2 : float
  %4 = ddx.coarse %3 : float
  %5 = ddx.fine %3 : float
  %6 = ddy.coarse %3 : float
  %7 = ddy.fine %3 : float
  %8 = make %4, %5, %6, %7 : float4
  %9 = load @out : bytes<rw>
  %10 = mul %0, uint(16) : uint
  byte_store %9, %10, %8
  return
}
entry compute \"main\" main threads 4 1 1";
    let input = Bind::Buffer(floats(&[1.0, 2.0, 10.0, 20.0]));
    let out = run(ir, [1; 3], &[("out", room(16)), ("in", input)]);
    let expected = [
        [1.0, 1.0, 9.0, 9.0],
        [1.0, 1.0, 9.0, 18.0],
        [1.0, 10.0, 9.0, 9.0],
        [1.0, 10.0, 9.0, 18.0],
    ];
    assert_eq!(out.floats("out"), expected.concat());
}

#[test]
fn the_wave_size_is_the_choice_of_the_shader_and_then_of_the_host() {
    let ir = "param @out: structured<uint, rw, c> in handle
fn main(%0/i: uint sys(SV_DispatchThreadID 0), %1/n: uint sys(SV_WaveLaneCount 0)) -> void {
  %2 = wave.sum uint(1) : uint
  %3 = mul %2, uint(1000) : uint
  %4 = add %3, %1 : uint
  %5 = load @out : structured<uint, rw, c>
  %6 = buf_ptr %5, %0 : ptr<storage, uint>
  store %6, %4
  return
}
entry compute \"main\" main threads 6 1 1";
    for (wave, expected) in [
        (1, [1001; 6]),
        (4, [4004, 4004, 4004, 4004, 2004, 2004]),
        (8, [6008; 6]),
        (1000, [6128; 6]),
    ] {
        for order in ORDERS {
            let options = Options {
                order,
                wave,
                ..Options::default()
            };
            let out = run_as::<Mono>(ir, [1; 3], &[("out", room(6))], &options).unwrap();
            assert_eq!(out.words("out"), expected);
        }
    }
    for (asked, lanes) in [("4", 4), ("8 to 32", 8), ("8 to 32 best 16", 16)] {
        let ir = format!("{ir} setup(lanes {asked})");
        let out = run(&ir, [1; 3], &[("out", room(6))]);
        assert_eq!(out.words("out")[0] % 1000, lanes, "{asked}");
    }
}

/// What a shader prints in one thread.
fn printed(args: &str) -> String {
    let ir = format!(
        "param @out: structured<uint, rw, c> in handle
fn main() -> void {{
  printf {args}
  return
}}
entry compute \"main\" main threads 1 1 1"
    );
    run(&ir, [1; 3], &[("out", room(1))])
        .report
        .text
        .to_string()
}

/// The expected texts are those of `printf` in the C library.
#[test]
fn printf_follows_the_c_standard() {
    let cases = [
        (r#""plain 100%%\n""#, "plain 100%\n"),
        (
            r#""%d %i %u", int(-5), int(7), uint(4000000000)"#,
            "-5 7 4000000000",
        ),
        (r#""%u", int(-1)"#, "4294967295"),
        (
            r#""[%5d|%-5d|%05d|%+d|% d]", int(42), int(42), int(42), int(42), int(42)"#,
            "[   42|42   |00042|+42| 42]",
        ),
        (
            r#""[%05d|%.3d|%8.3d]", int(-42), int(7), int(-7)"#,
            "[-0042|007|    -007]",
        ),
        (
            r#""%x %X %#x %#o %08x", uint(255), uint(255), uint(255), uint(8), uint(48879)"#,
            "ff FF 0xff 010 0000beef",
        ),
        (r#""%x", int8_t(-1)"#, "ff"),
        (
            r#""%ld %llu", int64_t(-9000000000), uint64_t(18446744073709551615)"#,
            "-9000000000 18446744073709551615",
        ),
        (
            r#""%f %.2f %8.3f %-8.1f|", float(1.5), float(3.14159), float(-2.5), float(0.25)"#,
            "1.500000 3.14   -2.500 0.2     |",
        ),
        (r#""%f", float(0.1)"#, "0.100000"),
        (r#""%.10f", float(0.1)"#, "0.1000000015"),
        (
            r#""%.0f %.0f %#.0f", float(0.5), float(1.5), float(2.0)"#,
            "0 2 2.",
        ),
        (
            r#""%e %.2E", float(12345.678), double(0.00012)"#,
            "1.234568e+04 1.20E-04",
        ),
        (
            r#""%g %g %g %g", float(100000.0), float(1000000.0), float(0.0001), float(0.00001)"#,
            "100000 1e+06 0.0001 1e-05",
        ),
        (
            r#""%.3g %#g", float(1234.0), float(1.0)"#,
            "1.23e+03 1.00000",
        ),
        (
            r#""%f %F %5.1f|%-6f|%06f", float(0x7f800000), float(0xff800000), float(0x7fc00000), float(0x7f800000), float(0x7f800000)"#,
            "inf -INF   nan|inf   |   inf",
        ),
        (
            r#""%a %.1a %a", double(1.0), double(1.6), double(0.0)"#,
            "0x1p+0 0x1.ap+0 0x0p+0",
        ),
        (r#""%c%c", int(65), uint(12354)"#, "A\u{3042}"),
        (
            r#""%s=%5s|%-5s|%.2s", "name", "ab", "ab", "abcdef""#,
            "name=   ab|ab   |ab",
        ),
        (
            r#""%*d %.*f", int(5), int(42), int(1), float(2.25)"#,
            "   42 2.2",
        ),
        (
            r#""%v2f %v3d", const<float2>{float(1.0), float(2.0)}, const<int3>{int(1), int(2), int(3)}"#,
            "1.000000, 2.000000 1, 2, 3",
        ),
        (r#""%d", const<int2>{int(1), int(2)}"#, "1, 2"),
        (r#""%f %d", int(3), float(3.9)"#, "3.000000 3"),
        (r#""%d %d", int(1)"#, "1 "),
        (r#""%5""#, "%"),
    ];
    for (args, expected) in cases {
        assert_eq!(printed(args), expected, "printf {args}");
    }
}

#[test]
fn threads_print_in_their_order() {
    let ir = r#"param @out: structured<uint, rw, c> in handle
fn main(%0/id: uint3 sys(SV_DispatchThreadID 0)) -> void {
  %1 = swizzle.x %0 : uint
  printf "a%u ", %1
  barrier.sync.shared
  %2 = bitand %1, uint(1) : uint
  %3 = eq %2, uint(0) : bool
  if^4 %3 {
    printf "even\n"
    break^4
  } else {
    printf "odd %v3u\n", %0
    break^4
  }
  return
}
entry compute "main" main threads 3 1 1"#;
    let out = run(ir, [2, 1, 1], &[("out", room(1))]);
    assert_eq!(
        out.report.text.as_str(),
        "a0 even\na1 odd 1, 0, 0\na2 even\na3 odd 3, 0, 0\na4 even\na5 odd 5, 0, 0\n"
    );
}

#[test]
fn threads_of_a_group_can_form_quads() {
    let ir = |[down, across]: [&str; 2], setup: &str| {
        format!(
            "param @out: structured<float, rw, c> in handle
fn main(%0/i: uint sys(SV_GroupIndex 0), %1/at: uint3 sys(SV_GroupThreadID 0)) -> void {{
  %2 = cast %1 : float3
  %3 = swizzle.x %2 : float
  %4 = swizzle.y %2 : float
  %5 = mul %4, float(10.0) : float
  %6 = add %3, %5 : float
  %7 = {down} %6 : float
  %8 = {across} %6 : float
  %9 = sub %7, %8 : float
  %10 = load @out : structured<float, rw, c>
  %11 = buf_ptr %10, %0 : ptr<storage, float>
  store %11, %9
  return
}}
entry compute \"main\" main threads 4 2 2 setup({setup})"
        )
    };
    let found = |ops, setup: &str| run(&ir(ops, setup), [1; 3], &[("out", room(16))]).floats("out");
    let slopes = ["ddy", "ddx"];
    let reads = ["wave.quad_read_y", "wave.quad_read_x"];
    // In a quad, the thread below is ten further than the first one, and the thread to the right is one further.
    // Threads that follow each other are all in one row of the group.
    // When nothing is written, only a derivative gives quads to a group with a second direction.
    for (setup, of_slopes, of_reads) in [
        ("fours quads", 9.0, 9.0),
        ("fours rows", 1.0, 1.0),
        ("lanes 8, fours quads", 9.0, 9.0),
        ("lanes 8", 9.0, 1.0),
    ] {
        assert_eq!(found(slopes, setup), [of_slopes; 16], "{setup}");
        assert_eq!(found(reads, setup)[0], of_reads, "{setup}");
    }
}
