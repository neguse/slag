//! Variables, buffers, pointers and atomic operations.

use crate::common::*;
use slag_base::Shared;
use slag_interp::*;
use slag_ir::{Format, Lang, Mono, Platform, Rules, Target, TexShape};
use slag_layout::Layouts;

/// Runs `body` in one thread with `out` as a raw buffer in `%0`.
fn single(globals: &str, body: &str, size: usize, binds: &[(&str, Bind)]) -> Out {
    let ir = format!(
        "{globals}
param @out: bytes<rw> in handle
fn main() -> void {{
  %0 = load @out : bytes<rw>
{body}
  return
}}
entry compute \"main\" main threads 1 1 1"
    );
    let mut all = vec![("out", room(size))];
    all.extend_from_slice(binds);
    run(&ir, [1; 3], &all)
}

fn events(out: &Out) -> Vec<(Event, u64)> {
    out.report
        .events
        .iter()
        .map(|c| (c.event, c.times))
        .collect()
}

#[test]
fn values_have_the_layout_of_c() {
    // The fields need padding, a column-major matrix is stored by columns, and a `bool` takes one byte.
    let globals = "struct Inner { a: uint8_t, b: double, c: bool }
struct Outer { x: uint8_t, inner: $Inner, m: float2x3c, n: float2x3, v: uint16_t3, last: $Inner[2] }
param @data: structured<$Outer, rw, c> in handle
param @more: structured<$Outer, rw, c> in handle";
    let mut data = vec![0u8; 2 * 136];
    let one = &mut data[136..];
    let mut put = |at: usize, b: &[u8]| one[at..at + b.len()].copy_from_slice(b);
    put(0, &[200]);
    put(8, &[7]);
    put(16, &2.5f64.to_le_bytes());
    put(24, &[1]);
    put(32, &floats(&[1.0, 4.0, 2.0, 5.0, 3.0, 6.0]));
    put(56, &floats(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]));
    put(80, &[1, 0, 2, 0, 3, 0]);
    put(88, &[8]);
    put(96, &0.5f64.to_le_bytes());
    put(112, &[9]);
    put(120, &(-1.0f64).to_le_bytes());
    put(128, &[1]);
    let body = "  %1 = load @data : structured<$Outer, rw, c>
  %2 = buf_ptr %1, uint(1) : ptr<storage, $Outer>
  %3 = load %2 : $Outer
  %4 = field.2 %3 : float2x3c
  %5 = cast %4 : float2x3
  byte_store %0, uint(0), %5
  %6 = field.4 %3 : uint16_t3
  %7 = cast %6 : uint3
  byte_store %0, uint(24), %7
  %8 = field_ptr.5 %2 : ptr<storage, $Inner[2]>
  %9 = elem_ptr %8, int(1) : ptr<storage, $Inner>
  %10 = field_ptr.1 %9 : ptr<storage, double>
  %11 = load %10 : double
  %12 = cast %11 : float
  byte_store %0, uint(36), %12
  %13 = field_ptr.2 %2 : ptr<storage, float2x3c>
  %14 = elem_ptr %13, uint(1) : ptr<storage, float3>
  %15 = load %14 : float3
  byte_store %0, uint(40), %15
  %16 = elem_ptr %14, uint(2) : ptr<storage, float>
  %17 = load %16 : float
  byte_store %0, uint(52), %17
  %18 = load @more : structured<$Outer, rw, c>
  %19 = buf_ptr %18, uint(0) : ptr<storage, $Outer>
  store %19, %3
  %20 = buf_len %1 : uint
  byte_store %0, uint(56), %20
  %21 = buf_stride %1 : uint
  byte_store %0, uint(60), %21";
    let more = Bind::Buffer(vec![0; 136]);
    let out = single(
        globals,
        body,
        16,
        &[("data", Bind::Buffer(data.clone())), ("more", more)],
    );
    let mut expected = floats(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
    expected.extend(bytes(&[1, 2, 3]));
    expected.extend(floats(&[-1.0, 4.0, 5.0, 6.0, 6.0]));
    expected.extend(bytes(&[2, 136]));
    assert_eq!(out.bytes("out"), expected);
    assert_eq!(out.bytes("more"), &data[136..]);
    assert!(events(&out).is_empty());
}

#[test]
fn parts_of_variables_are_written_alone() {
    let body = "  %1 = var : ptr<local, int4[3]>
  store %1, zero<int4[3]>
  %2 = elem_ptr %1, uint(1) : ptr<local, int4>
  store_swizzle.wy %2, const<int2>{int(4), int(2)}
  %3 = elem_ptr %2, int(0) : ptr<local, int>
  store %3, int(1)
  %4 = load %1 : int4[3]
  byte_store %0, uint(0), %4
  %5 = var : ptr<local, float2x2>
  store %5, const<float2x2>{const<float2>{float(1.0), float(2.0)}, const<float2>{float(3.0), float(4.0)}}
  %6 = elem_ptr %5, uint(1) : ptr<local, float2>
  store %6, const<float2>{float(5.0), float(6.0)}
  %7 = load %5 : float2x2
  %8 = cast %7 : int2x2
  byte_store %0, uint(48), %8";
    let out = single("", body, 16, &[]);
    assert_eq!(
        out.words("out"),
        [0, 0, 0, 0, 1, 2, 0, 4, 0, 0, 0, 0, 1, 2, 5, 6]
    );
    // Memory that the host sees keeps what the mask leaves out.
    let globals = "param @m: structured<float2x2c, rw, c> in handle";
    let body = "  %1 = load @m : structured<float2x2c, rw, c>
  %2 = buf_ptr %1, uint(0) : ptr<storage, float2x2c>
  %3 = elem_ptr %2, uint(1) : ptr<storage, float2>
  store_swizzle.y %3, float(9.0)";
    let m = Bind::Buffer(floats(&[1.0, 2.0, 3.0, 4.0]));
    let out = single(globals, body, 1, &[("m", m)]);
    assert_eq!(out.floats("m"), [1.0, 2.0, 3.0, 9.0]);
}

#[test]
fn globals_have_first_values() {
    let globals = "static @s: int2 in private = const<int2>{int(3), int(4)}
const @table: uint[4] in private = const<uint[4]>{uint(10), uint(20), uint(30), uint(40)}
spec 7 @size: uint in private = uint(5)
spec 8 @flag: bool in private = true
shared @g: uint in shared
static @p: ptr<shared, uint> in private = @g";
    let body = "  %1 = load @s : int2
  byte_store %0, uint(0), %1
  %2 = elem_ptr @table, uint(2) : ptr<private, uint>
  %3 = load %2 : uint
  byte_store %0, uint(8), %3
  %4 = load @size : uint
  byte_store %0, uint(12), %4
  %5 = load @flag : bool
  %6 = cast %5 : uint
  byte_store %0, uint(16), %6
  store @g, uint(77)
  %7 = load @p : ptr<shared, uint>
  %8 = load %7 : uint
  byte_store %0, uint(20), %8";
    let out = single(globals, body, 6, &[]);
    assert_eq!(out.words("out"), [3, 4, 30, 5, 1, 77]);
}

#[test]
fn the_host_replaces_specialization_constants() {
    let ir = "spec 7 @size: int8_t in private = int8_t(5)
param @out: structured<int, rw, c> in handle
fn main() -> void {
  %0 = load @size : int8_t
  %1 = cast %0 : int
  %2 = load @out : structured<int, rw, c>
  %3 = buf_ptr %2, uint(0) : ptr<storage, int>
  store %3, %1
  return
}
entry compute \"main\" main threads 1 1 1";
    let mut names = slag_base::Names::new();
    let module = slag_ir::parse_ok::<Mono>(ir, &mut names);
    let program = Program::new(&module, &names).unwrap();
    let mut host = Host::new();
    let buffer = host.add_buffer(&[0; 4]);
    host.bind(program.param("out").unwrap(), 0, buffer);
    host.specialize(7, 0xff);
    let entry = program.entry("main").unwrap();
    let mut meter = slag_base::Meter::unlimited();
    dispatch(
        &program,
        entry,
        [1; 3],
        &mut host,
        &Options::default(),
        &mut meter,
    )
    .unwrap();
    assert_eq!(host.buffer(buffer).unwrap().bytes[..], [0xff; 4]);
}

#[test]
fn undefined_variables_have_a_pattern_and_are_reported() {
    let body = "  %1 = var : ptr<local, uint>
  %2 = load %1 : uint
  byte_store %0, uint(0), %2
  %3 = var : ptr<local, uint2>
  store_swizzle.y %3, uint(1)
  %4 = load %3 : uint2
  byte_store %0, uint(4), %4";
    let out = single("", body, 3, &[]);
    assert_eq!(out.words("out"), [0xcdcd_cdcd, 0xcdcd_cdcd, 1]);
    assert_eq!(events(&out), [(Event::Undefined, 1)]);
}

#[test]
fn copies_of_the_compiler_do_not_look_at_what_they_copy() {
    // Only a variable without a name is one of the compiler.
    let copies = |name: &str, look: &str| {
        let body = format!(
            "  %1 = var \"v\" : ptr<local, uint3>
  %2 = var{name} : ptr<local, uint>
  %3 = load %1 : uint3
  %4 = swizzle.y %3 : uint
  store %2, %4
  %5 = load %2 : uint
  store_swizzle.y %1, %5
{look}"
        );
        events(&single("", &body, 2, &[]))
    };
    assert_eq!(copies("", ""), []);
    let twice = [(Event::Undefined, 1)];
    assert_eq!(copies(" \"mine\"", ""), twice);
    // What was undefined is so in the new place as well.
    let look = "  %6 = load %2 : uint
  byte_store %0, uint(0), %6";
    assert_eq!(copies("", look), twice);
    let look = "  %6 = load %1 : uint3
  %7 = swizzle.x %6 : uint
  byte_store %0, uint(0), %7";
    assert_eq!(copies("", look), twice);
    // Nobody can see later that a buffer got nothing.
    let direct = "  %1 = var : ptr<local, uint>
  %2 = load %1 : uint
  %3 = byte_ptr %0, uint(4) : ptr<storage, uint>
  store %3, %2";
    assert_eq!(events(&single("", direct, 2, &[])), twice);
}

#[test]
fn an_index_that_was_never_written_is_an_event_in_a_copy_too() {
    // The pattern of such a variable leads to the place 1.
    let body = "  %1 = var \"all\" : ptr<local, uint[4]>
  %2 = elem_ptr %1, uint(1) : ptr<local, uint>
  store %2, uint(7)
  %3 = var \"which\" : ptr<local, uint>
  %4 = var : ptr<local, uint>
  %5 = load %3 : uint
  %6 = bitand %5, uint(3) : uint
  %7 = elem_ptr %1, %6 : ptr<local, uint>
  %8 = load %7 : uint
  store %4, %8
  %9 = load %4 : uint
  byte_store %0, uint(0), %9";
    let out = single("", body, 1, &[]);
    assert_eq!(out.words("out"), [7]);
    assert_eq!(events(&out), [(Event::Undefined, 1)]);
}

#[test]
fn a_variable_in_a_loop_starts_undefined_again() {
    let body = "  loop^1 (%1: uint = uint(0)) {
    %2 = var : ptr<local, uint>
    %3 = load %2 : uint
    %4 = shl %1, uint(2) : uint
    byte_store %0, %4, %3
    store %2, %1
    continue^1
  } step () {
    %5 = add %1, uint(1) : uint
    %6 = eq %5, uint(3) : bool
    if^10 %6 {
      break^1
    } else {
      break^10
    }
    next^1 %5
  }";
    let out = single("", body, 3, &[]);
    assert_eq!(out.words("out"), [0xcdcd_cdcd; 3]);
}

#[test]
fn reading_outside_gives_zero_and_writing_outside_does_nothing() {
    let globals = "param @b: structured<uint2, rw, c> in handle";
    let body = "  %1 = load @b : structured<uint2, rw, c>
  %2 = buf_ptr %1, uint(2) : ptr<storage, uint2>
  %3 = load %2 : uint2
  byte_store %0, uint(0), %3
  store %2, const<uint2>{uint(8), uint(8)}
  %4 = buf_ptr %1, int(-1) : ptr<storage, uint2>
  store %4, const<uint2>{uint(8), uint(8)}
  %5 = var : ptr<local, uint[2]>
  store %5, const<uint[2]>{uint(5), uint(6)}
  %6 = elem_ptr %5, uint(2) : ptr<local, uint>
  store %6, uint(9)
  %7 = load %6 : uint
  byte_store %0, uint(8), %7
  %8 = load %5 : uint[2]
  byte_store %0, uint(12), %8
  %9 = byte_load %0, uint(1000) : uint
  byte_store %0, uint(18), uint(4294967295)
  byte_store %0, uint(4294967295), uint(1)
  %10 = byte_load %0, uint(16) : uint2";
    let b = Bind::Buffer(bytes(&[1, 2, 3, 4]));
    let out = single(globals, body, 5, &[("b", b)]);
    assert_eq!(out.words("out"), [0, 0, 0, 5, 6]);
    assert_eq!(out.words("b"), [1, 2, 3, 4]);
    // The last two places are no multiples of 4 either.
    let expected = [
        (Event::ReadOutside, 4),
        (Event::WriteOutside, 5),
        (Event::Undefined, 2),
    ];
    assert_eq!(events(&out), expected);
}

/// The members before the array do not count, and neither does what is too short for an element.
#[test]
fn the_length_of_an_open_array_starts_at_the_array() {
    let globals = "struct Block { count: uint, list: float2[] }
param @block: storage<$Block, rw, c> in handle";
    let body = "  %1 = load @block : storage<$Block, rw, c>
  %2 = buf_len %1 : uint
  byte_store %0, uint(0), %2";
    for (words, length) in [(8, 3), (2, 0), (1, 0), (0, 0)] {
        let b = Bind::Buffer(bytes(&vec![0; words]));
        let out = single(globals, body, 1, &[("block", b)]);
        assert_eq!(out.words("out"), [length], "{words} words");
    }
}

#[test]
fn raw_buffers_take_any_offset_and_type() {
    let body = "  byte_store %0, uint(1), uint16_t(4660)
  byte_store %0, uint(8), const<double2>{double(1.0), double(2.0)}
  %1 = byte_load %0, uint(1) : uint8_t
  %2 = cast %1 : uint
  byte_store %0, uint(24), %2
  %3 = byte_load %0, uint(12) : uint3
  byte_store %0, uint(28), %3
  %4 = buf_len %0 : uint
  byte_store %0, uint(40), %4
  %5 = byte_ptr %0, uint(40) : ptr<storage, uint>
  %6 = atomic.add.device %5, uint(1) : uint";
    let out = single("", body, 11, &[]);
    assert_eq!(
        out.words("out"),
        [
            0x0012_3400,
            0,
            0,
            0x3ff0_0000,
            0,
            0x4000_0000,
            0x34,
            0x3ff0_0000,
            0,
            0x4000_0000,
            45
        ]
    );
}

/// The places are those that code for a target reads, where a `bool` in memory is a word.
#[test]
fn raw_buffers_follow_the_rules_that_the_host_chooses() {
    let ir = "struct Item { on: bool, at: float3, m: float3x2, by: bool2 }
param @out: bytes<rw> in handle
fn main() -> void {
  %0 = load @out : bytes<rw>
  byte_store %0, uint(0), const<$Item>{bool(1), const<float3>{float(1.0), float(2.0), float(3.0)}, const<float3x2>{const<float2>{float(1.0), float(2.0)}, const<float2>{float(3.0), float(4.0)}, const<float2>{float(5.0), float(6.0)}}, const<bool2>{bool(0), bool(1)}}
  %1 = byte_load %0, uint(0) : $Item
  %2 = field.3 %1 : bool2
  %3 = cast %2 : uint2
  byte_store %0, uint(64), %3
  byte_store %0, uint(72), bool(1)
  return
}
entry compute \"main\" main threads 1 1 1";
    let mut names = slag_base::Names::new();
    let module = slag_ir::parse_ok::<Mono>(ir, &mut names);
    let written = |rules| -> Vec<u32> {
        let program = {
            let mut options = slag_layout::Options::new(Platform::new(Lang::Interp));
            options.platform.storage_rules = Some(rules);
            let memory = Memory::new(&module, Layouts::new(options)).unwrap();
            Program::with_memory(&module, &names, Shared::new(memory)).unwrap()
        };
        let mut host = Host::new();
        let buffer = host.add_buffer(&[0; 76]);
        host.bind(program.param("out").unwrap(), 0, buffer);
        let entry = program.entry("main").unwrap();
        let (options, mut meter) = (Options::default(), slag_base::Meter::unlimited());
        dispatch(&program, entry, [1; 3], &mut host, &options, &mut meter).unwrap();
        let bytes = host.buffer(buffer).unwrap().bytes.chunks(4);
        bytes
            .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
            .collect()
    };
    let [a, b, c, d, e, f] = [1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0].map(f32::to_bits);
    assert_eq!(
        written(Rules::Scalar),
        [1, a, b, c, a, b, c, d, e, f, 0, 1, 0, 0, 0, 0, 0, 1, 1]
    );
    assert_eq!(
        written(Rules::Std430),
        [1, 0, 0, 0, a, b, c, 0, a, b, c, d, e, f, 0, 1, 0, 1, 1]
    );
}

#[test]
fn constant_data_and_blocks_hold_resources() {
    let globals = "struct Data { scale: float, offset: float3 }
struct Block { data: $Data, values: structured<uint, ro, c>, more: cbuffer<$Data, c> }
param @data: cbuffer<$Data, c> in handle
param @block: block<$Block, c> in handle
param @plain: $Data in uniform
param @many: bytes<ro>[3] in handle";
    let body = "  %1 = load @data : cbuffer<$Data, c>
  %2 = const_ptr %1 : ptr<uniform, $Data>
  %3 = field_ptr.1 %2 : ptr<uniform, float3>
  %4 = load %3 : float3
  byte_store %0, uint(0), %4
  %5 = load @block : block<$Block, c>
  %6 = const_ptr %5 : ptr<uniform, $Block>
  %7 = field_ptr.1 %6 : ptr<uniform, structured<uint, ro, c>>
  %8 = load %7 : structured<uint, ro, c>
  %9 = buf_ptr %8, uint(1) : ptr<storage, uint>
  %10 = load %9 : uint
  byte_store %0, uint(12), %10
  %11 = field_ptr.2 %6 : ptr<uniform, cbuffer<$Data, c>>
  %12 = load %11 : cbuffer<$Data, c>
  %13 = const_ptr %12 : ptr<uniform, $Data>
  %14 = field_ptr.0 %13 : ptr<uniform, float>
  %15 = load %14 : float
  byte_store %0, uint(16), %15
  %16 = field_ptr.1 @plain : ptr<uniform, float3>
  %17 = elem_ptr %16, uint(2) : ptr<uniform, float>
  %18 = load %17 : float
  byte_store %0, uint(20), %18
  %19 = elem_ptr @many, uint(1) : ptr<handle, bytes<ro>>
  %20 = load %19 : bytes<ro>
  %21 = byte_load %20, uint(0) : uint
  byte_store %0, uint(24), %21
  %22 = elem_ptr @many, uint(2) : ptr<handle, bytes<ro>>
  %23 = load %22 : bytes<ro>
  %24 = byte_load %23, uint(0) : uint
  byte_store %0, uint(28), %24";
    let data = |x: f32| floats(&[x, x + 1.0, x + 2.0, x + 3.0]);
    let inner = vec![(16, words(&[5, 6])), (32, Bind::Buffer(data(30.0)))];
    let binds = [
        ("data", Bind::Buffer(data(10.0))),
        ("block", Bind::Block(vec![0; 40], inner)),
        ("plain", Bind::Data(data(20.0))),
        // The third element stays unbound.
        (
            "many",
            Bind::Handles(48, vec![(0, words(&[1])), (16, words(&[2]))]),
        ),
    ];
    let out = single(globals, body, 8, &binds);
    let mut expected = floats(&[11.0, 12.0, 13.0]);
    expected.extend(bytes(&[6]));
    expected.extend(floats(&[30.0, 23.0]));
    expected.extend(bytes(&[2, 0]));
    assert_eq!(out.bytes("out"), expected);
    assert_eq!(events(&out), [(Event::MissingResource, 1)]);
}

#[test]
fn numbers_name_resources() {
    let globals = "param @name: uint2 in uniform
param @tex: tex<2d, float> in handle
param @s: sampler in handle";
    let body = "  %1 = load @name : uint2
  %2 = descriptor %1 : bytes<ro>
  %3 = byte_load %2, uint(4) : uint
  byte_store %0, uint(0), %3
  %4 = load @tex : tex<2d, float>
  %5 = load @s : sampler
  %6 = tex_combine %4, %5 : tex<2d, float, combined>
  %7 = tex_part %6 : tex<2d, float>
  %8 = tex_part %6 : sampler
  %9 = tex_sample.level %7, %8, zero<float2>, float(0.0) : float
  byte_store %0, uint(4), %9
  %10 = tex_sample.level %6, zero<float2>, float(0.0) : float
  byte_store %0, uint(8), %10
  %11 = elem %1, uint(0) : uint
  %12 = cast %11 : uint64_t
  %13 = resource_at %12 : bytes<ro>
  %14 = byte_load %13, uint(0) : uint
  byte_store %0, uint(12), %14";
    let mut gray = Image::new(
        TexShape::D2,
        Format::from_name("r32f").unwrap(),
        [1; 3],
        1,
        1,
        1,
    )
    .unwrap();
    gray.texels = list(&floats(&[2.5]));
    let binds = [
        ("name", Bind::Handles(8, vec![(0, words(&[7, 8]))])),
        ("tex", Bind::Image(gray)),
        ("s", Bind::Sampler(Sampler::default())),
    ];
    let out = single(globals, body, 4, &binds);
    let mut expected = bytes(&[8]);
    expected.extend(floats(&[2.5, 2.5]));
    expected.extend(bytes(&[7]));
    assert_eq!(out.bytes("out"), expected);
}

#[test]
fn counters_append_and_consume() {
    let ir = "param @out: structured<uint, rw, c> in handle
param @a: structured<uint, append, c> in handle
param @c: structured<uint, consume, c> in handle
fn main(%0/i: uint sys(SV_GroupIndex 0)) -> void {
  %1 = load @out : structured<uint, rw, c>
  %2 = load @a : structured<uint, append, c>
  %3 = load @c : structured<uint, consume, c>
  %4 = buf_count.1 %1 : uint
  %5 = buf_consume %3 : uint
  buf_append %2, %5
  %6 = buf_ptr %1, %0 : ptr<storage, uint>
  store %6, %4
  return
}
entry compute \"main\" main threads 3 1 1";
    let mut names = slag_base::Names::new();
    let module = slag_ir::parse_ok::<Mono>(ir, &mut names);
    let program = Program::new(&module, &names).unwrap();
    let binds = [
        ("out", room(3)),
        ("a", room(2)),
        ("c", words(&[10, 11, 12, 13])),
    ];
    let (mut host, handles) = set_up(&program, &binds);
    host.buffer_mut(handles[2].1).unwrap().counter = 4;
    let entry = program.entry("main").unwrap();
    let mut meter = slag_base::Meter::unlimited();
    let report = dispatch(
        &program,
        entry,
        [1; 3],
        &mut host,
        &Options::default(),
        &mut meter,
    )
    .unwrap();
    let buffer = |k: usize| host.buffer(handles[k].1).unwrap();
    assert_eq!(buffer(0).bytes[..], bytes(&[0, 1, 2]));
    assert_eq!(buffer(1).bytes[..], bytes(&[13, 12]));
    assert_eq!([0, 1, 2].map(|k| buffer(k).counter), [3, 3, 1]);
    assert_eq!(report.times(Event::WriteOutside), 1);
}

#[test]
fn atomic_operations_give_the_old_value() {
    let ir = "struct R { a: int4, b: int4, c: int3, d: int }
static @r: $R in private
param @out: structured<uint, rw, c> in handle
param @data: structured<int, rw, c> in handle
param @wide: structured<uint64_t, rw, c> in handle
param @real: structured<float, rw, c> in handle
shared @g: uint in shared
fn main() -> void {
  %0 = load @out : structured<uint, rw, c>
  %1 = load @data : structured<int, rw, c>
  %2 = buf_ptr %1, uint(0) : ptr<storage, int>
  %3 = atomic.add.device %2, int(5) : int
  %4 = atomic.sub.device %2, int(1) : int
  %5 = atomic.min.device %2, int(-7) : int
  %6 = atomic.max.device %2, int(3) : int
  %7 = atomic.and.device %2, int(2) : int
  %8 = atomic.or.device %2, int(8) : int
  %9 = atomic.xor.device %2, int(-1) : int
  %10 = atomic.exchange.device %2, int(100) : int
  %11 = atomic.compare_exchange.device %2, int(1), int(99) : int
  %12 = atomic.compare_exchange.device %2, int(1), int(100) : int
  %13 = atomic.load.device %2 : int
  %14 = make %3, %4, %5, %6 : int4
  %15 = make %7, %8, %9, %10 : int4
  %16 = make %11, %12, %13 : int3
  %17 = make %14, %15, %16, int(0) : $R
  %18 = buf_ptr %1, uint(1) : ptr<storage, int>
  %19 = field_ptr.0 @r : ptr<private, int4>
  store @r, %17
  %20 = load %19 : int4
  %21 = dot %20, const<int4>{int(1), int(1), int(1), int(1)} : int
  store %18, %21
  %22 = load @wide : structured<uint64_t, rw, c>
  %23 = buf_ptr %22, uint(0) : ptr<storage, uint64_t>
  %24 = atomic.add.device %23, uint64_t(1) : uint64_t
  %25 = load @real : structured<float, rw, c>
  %26 = buf_ptr %25, uint(0) : ptr<storage, float>
  %27 = atomic.add.device %26, float(0.5) : float
  %28 = atomic.max.device %26, float(9.0) : float
  %29 = atomic.store.workgroup @g, uint(4) : uint
  %30 = atomic.add.workgroup @g, uint(1) : uint
  %31 = load @g : uint
  %32 = buf_ptr %0, uint(0) : ptr<storage, uint>
  store %32, %31
  return
}
entry compute \"main\" main threads 1 1 1";
    let out = run(
        ir,
        [1; 3],
        &[
            ("out", room(1)),
            ("data", words(&[10, 0])),
            ("wide", words(&[u32::MAX, 0])),
            ("real", Bind::Buffer(floats(&[1.0]))),
        ],
    );
    // 10 -> 15 -> 14 -> -7 -> 3 -> 2 -> 10 -> -11 -> 100 -> 100 -> 1
    assert_eq!(out.words("data"), [1, (10 + 15 + 14 - 7) as u32]);
    assert_eq!(out.words("wide"), [0, 1]);
    assert_eq!(out.floats("real"), [9.0]);
    assert_eq!(out.words("out"), [5]);
    assert!(events(&out).is_empty(), "{:?}", events(&out));
}

#[test]
fn atomics_go_through_the_threads_in_order() {
    let ir = "param @out: structured<uint, rw, c> in handle
param @sum: structured<uint, rw, c> in handle
fn main(%0/i: uint sys(SV_GroupIndex 0)) -> void {
  %1 = load @sum : structured<uint, rw, c>
  %2 = buf_ptr %1, uint(0) : ptr<storage, uint>
  %3 = atomic.add.device %2, %0 : uint
  %4 = load @out : structured<uint, rw, c>
  %5 = buf_ptr %4, %0 : ptr<storage, uint>
  store %5, %3
  return
}
entry compute \"main\" main threads 5 1 1";
    let results = ORDERS.map(|order| {
        let options = Options {
            order,
            wave: 2,
            ..Options::default()
        };
        let out =
            run_as::<Mono>(ir, [1; 3], &[("out", room(5)), ("sum", room(1))], &options).unwrap();
        assert_eq!(out.words("sum"), [10]);
        out.words("out")
    });
    assert_eq!(results[0], [0, 0, 1, 3, 6]);
    assert_eq!(results[1], [10, 9, 7, 4, 0]);
    assert_eq!(results[2], results[0]);
    assert_eq!(results[3], results[1]);
}

#[test]
fn device_pointers_are_addresses() {
    let ir = "struct Node { value: uint, next: ptr<device, $Node> }
param @out: structured<uint, rw, c> in handle
param @first: ptr<device, $Node> in uniform
fn main() -> void {
  %0 = load @first : ptr<device, $Node>
  %1 = field_ptr.1 %0 : ptr<device, ptr<device, $Node>>
  %2 = load %1 : ptr<device, $Node>
  %3 = ptr_offset %2, int(-1) : ptr<device, $Node>
  %4 = field_ptr.0 %3 : ptr<device, uint>
  %5 = load %4 : uint
  %6 = ptr_to_int %2 : uint64_t
  %7 = add %6, uint64_t(16) : uint64_t
  %8 = int_to_ptr %7 : ptr<device, uint>
  store %8, %5
  %9 = ptr_cast %8 : ptr<device, uint16_t>
  %10 = load %9 : uint16_t
  %11 = cast %10 : uint
  %12 = load @out : structured<uint, rw, c>
  %13 = buf_ptr %12, uint(0) : ptr<storage, uint>
  store %13, %11
  return
}
entry compute \"main\" main threads 1 1 1";
    let mut names = slag_base::Names::new();
    let module = slag_ir::parse_ok::<Mono>(ir, &mut names);
    let program = Program::new(&module, &names).unwrap();
    let mut host = Host::new();
    let nodes = host.add_buffer(&[0; 48]);
    let out = host.add_buffer(&[0; 4]);
    let address = host.address(nodes);
    let b = host.buffer_mut(nodes).unwrap();
    b.bytes[..4].copy_from_slice(&0x0001_0002u32.to_le_bytes());
    b.bytes[8..16].copy_from_slice(&(address + 16).to_le_bytes());
    host.set(program.param("first").unwrap(), 0, &address.to_le_bytes());
    host.bind(program.param("out").unwrap(), 0, out);
    let entry = program.entry("main").unwrap();
    let mut meter = slag_base::Meter::unlimited();
    let report = dispatch(
        &program,
        entry,
        [1; 3],
        &mut host,
        &Options::default(),
        &mut meter,
    )
    .unwrap();
    assert_eq!(host.buffer(out).unwrap().bytes[..], [2, 0, 0, 0]);
    assert_eq!(host.buffer(nodes).unwrap().bytes[32..36], [2, 0, 1, 0]);
    assert!(report.events.is_empty());
}

/// The compiled code puts them at the same places, and a cast can lead from there to the data that follows.
#[test]
fn what_has_no_data_starts_at_a_multiple_of_its_alignment() {
    let globals = "struct Empty { }
struct Inner { e: $Empty, wide: uint64_t[0] }
struct Node { on: bool, tail: int[0], other: bool, end: float, e: $Empty, half: uint16_t, inner: $Inner, last: uint8_t }
param @nodes: structured<$Node, rw, c> in handle";
    let body = "  %1 = load @nodes : structured<$Node, rw, c>
  %2 = buf_ptr %1, uint(0) : ptr<storage, $Node>
  %3 = ptr_cast %2 : ptr<device, $Node>
  %4 = ptr_to_int %3 : uint64_t
  %5 = field_ptr.1 %3 : ptr<device, int[0]>
  %6 = ptr_to_int %5 : uint64_t
  %7 = sub %6, %4 : uint64_t
  byte_store %0, uint(0), %7
  %8 = field_ptr.2 %3 : ptr<device, bool>
  %9 = ptr_to_int %8 : uint64_t
  %10 = sub %9, %4 : uint64_t
  byte_store %0, uint(8), %10
  %11 = field_ptr.4 %3 : ptr<device, $Empty>
  %12 = ptr_to_int %11 : uint64_t
  %13 = sub %12, %4 : uint64_t
  byte_store %0, uint(16), %13
  %14 = field_ptr.6 %3 : ptr<device, $Inner>
  %15 = ptr_to_int %14 : uint64_t
  %16 = sub %15, %4 : uint64_t
  byte_store %0, uint(24), %16
  %17 = field_ptr.7 %3 : ptr<device, uint8_t>
  %18 = ptr_to_int %17 : uint64_t
  %19 = sub %18, %4 : uint64_t
  byte_store %0, uint(32), %19";
    let out = single(globals, body, 40, &[("nodes", room(16))]);
    let places: Vec<u32> = out.words("out").into_iter().step_by(2).collect();
    assert_eq!(places[..5], [4, 1, 8, 16, 10]);
    assert_eq!(events(&out), []);
}

/// The rules of a target may leave out the end of a struct from its size, but the next element is aligned all the same.
#[test]
fn elements_that_follow_each_other_are_aligned() {
    let ir = "struct Node [scalar size 20 align 8] { value: uint @0, next: ptr<device, $Node> @8, last: uint @16 }
param @out: structured<uint, rw, c> in handle
param @first: ptr<device, $Node> in uniform
param @all: structured<$Node, rw, scalar> in handle
fn main() -> void {
  %0 = load @first : ptr<device, $Node>
  %1 = ptr_offset %0, uint(2) : ptr<device, $Node>
  %2 = field_ptr.2 %1 : ptr<device, uint>
  %3 = load %2 : uint
  %4 = load @all : structured<$Node, rw, scalar>
  %5 = buf_ptr %4, uint(1) : ptr<storage, $Node>
  %6 = field_ptr.0 %5 : ptr<storage, uint>
  %7 = load %6 : uint
  %8 = load @out : structured<uint, rw, c>
  %9 = buf_ptr %8, uint(0) : ptr<storage, uint>
  %10 = add %3, %7 : uint
  store %9, %10
  return
}
entry compute \"main\" main threads 1 1 1";
    let mut names = slag_base::Names::new();
    let module = slag_ir::parse_ok::<Mono>(ir, &mut names);
    let program = Program::new(&module, &names).unwrap();
    let mut host = Host::new();
    let mut bytes = [0; 72];
    (bytes[24], bytes[2 * 24 + 16]) = (5, 7);
    let nodes = host.add_buffer(&bytes);
    let out = host.add_buffer(&[0; 4]);
    let address = host.address(nodes);
    host.set(program.param("first").unwrap(), 0, &address.to_le_bytes());
    host.bind(program.param("all").unwrap(), 0, nodes);
    host.bind(program.param("out").unwrap(), 0, out);
    let entry = program.entry("main").unwrap();
    let mut meter = slag_base::Meter::unlimited();
    let options = Options::default();
    let report = dispatch(&program, entry, [1; 3], &mut host, &options, &mut meter).unwrap();
    assert_eq!(host.buffer(out).unwrap().bytes[..], [12, 0, 0, 0]);
    assert!(report.events.is_empty());
}

#[test]
fn a_target_module_states_its_offsets_and_strides() {
    let ir = "struct Light [std430 size 48 align 16] { pos: float3 @0, power: float @12, m: float2[2 by 8] @16, rest: uint[2 by 4] @32 }
struct Lights [std430 size 48 align 16] { all: $Light[by 48] @0 }
param @lights: structured<$Light, rw, std430> in handle bind(descriptor 0 1)
param @vectors: structured<float3, ro, std430> in handle bind(descriptor 0 2)
fn main() -> void {
  %0 = load @lights : structured<$Light, rw, std430>
  %1 = buf_ptr %0, uint(1) : ptr<storage, $Light>
  %2 = field_ptr.2 %1 : ptr<storage, float2[2 by 8]>
  %3 = elem_ptr %2, uint(1) : ptr<storage, float2>
  store %3, const<float2>{float(1.0), float(2.0)}
  %4 = load @vectors : structured<float3, ro, std430>
  %5 = buf_ptr %4, uint(1) : ptr<storage, float3>
  %6 = load %5 : float3
  %7 = field_ptr.0 %1 : ptr<storage, float3>
  store %7, %6
  return
}
entry compute \"main\" main threads 1 1 1";
    let out = run_as::<Target>(
        ir,
        [1; 3],
        &[
            ("lights", room(24)),
            (
                "vectors",
                Bind::Buffer(floats(&[0.0, 0.0, 0.0, 0.0, 3.0, 4.0, 5.0, 0.0])),
            ),
        ],
        &Options::default(),
    )
    .unwrap();
    let mut expected = vec![0.0; 24];
    expected[12..15].copy_from_slice(&[3.0, 4.0, 5.0]);
    expected[18..20].copy_from_slice(&[1.0, 2.0]);
    assert_eq!(out.floats("lights"), expected);
}

/// Handles have the size of the interpreter, so the host finds them where the same arrays without strides have them.
#[test]
fn the_strides_of_an_argument_buffer_do_not_move_handles() {
    let ir = "param @out: bytes<rw> in handle bind(buffer 0 1)
param @block.all: bytes<ro>[2 by 8][3 by 32] in handle bind(buffer 0 0) bind(buffer 1 16)
fn main() -> void {
  %0 = load @out : bytes<rw>
  %1 = elem_ptr @block.all, uint(2) : ptr<handle, bytes<ro>[2 by 8]>
  %2 = elem_ptr %1, uint(1) : ptr<handle, bytes<ro>>
  %3 = load %2 : bytes<ro>
  %4 = byte_load.4 %3, uint(4) : uint
  byte_store.4 %0, uint(0), %4
  return
}
entry compute \"main\" main threads 1 1 1";
    let mut names = slag_base::Names::new();
    let module = slag_ir::parse_ok::<Target>(ir, &mut names);
    let program = Program::new(&module, &names).unwrap();
    let mut host = Host::new();
    let out = host.add_buffer(&[0; 4]);
    host.bind(program.param("out").unwrap(), 0, out);
    for k in 0..6u8 {
        let one = host.add_buffer(&[0, 0, 0, 0, k, 0, 0, 0]);
        host.bind(program.param("block.all").unwrap(), k as usize * 16, one);
    }
    let entry = program.entry("main").unwrap();
    let mut meter = slag_base::Meter::unlimited();
    let options = Options::default();
    dispatch(&program, entry, [1; 3], &mut host, &options, &mut meter).unwrap();
    assert_eq!(host.buffer(out).unwrap().bytes[..], [5, 0, 0, 0]);
}

#[test]
fn what_the_host_forgets_or_cannot_give_is_an_error() {
    let ir = "param @out: structured<uint, rw, c> in handle
fn main() -> void {
  %0 = load @out : structured<uint, rw, c>
  return
}
entry compute \"main\" main threads 1 1 1";
    let message = |r: Result<Out, Fault>| match r.err() {
        Some(Fault::Diag(d)) => d[0].message.to_string(),
        other => panic!("{other:?}"),
    };
    let options = Options::default();
    assert_eq!(
        message(run_as::<Mono>(ir, [1; 3], &[], &options)),
        "nothing is bound to the parameter 'out'"
    );
    let large = ir.replace("threads 1 1 1", "threads 1024 1024 1");
    let text = message(run_as::<Mono>(
        &large,
        [1; 3],
        &[("out", room(1))],
        &options,
    ));
    assert_eq!(text, "a group of 1048576 threads cannot run");
    let memory = "fn main() -> void {
  %0 = var : ptr<local, uint[1000000]>
  return
}
entry compute \"main\" main threads 1024 1 1";
    let text = message(run_as::<Mono>(memory, [1; 3], &[], &options));
    assert_eq!(text, "the shader needs more memory than the host allows");
    let huge = memory.replace("uint[1000000]", "uint[4294967295][4294967295]");
    let text = message(run_as::<Mono>(&huge, [1; 3], &[], &options));
    assert_eq!(text, "a value is too large to run");
}

/// The host may give fewer bytes than the element has. The status of a load says that no page is missing.
#[test]
fn a_buffer_can_end_inside_of_an_element() {
    let ir = "struct S { a: uint, b: uint, c: uint }
param @in: structured<$S, ro, c> in handle
param @out: structured<uint, rw, c> in handle
fn main() -> void {
  %0 = load @in : structured<$S, ro, c>
  %1 = buf_ptr %0, uint(1) : ptr<storage, $S>
  %2 = field_ptr.0 %1 : ptr<storage, uint>
  %3 = load %2 : uint
  %4, %5 = buf_load_status %0, uint(0) : $S, uint
  %6 = resident %5 : bool
  %7 = cast %6 : uint
  %8 = load @out : structured<uint, rw, c>
  %9 = buf_ptr %8, uint(0) : ptr<storage, uint>
  store %9, %3
  %10 = buf_ptr %8, uint(1) : ptr<storage, uint>
  store %10, %7
  %11 = field.2 %4 : uint
  %12 = buf_ptr %8, uint(2) : ptr<storage, uint>
  store %12, %11
  return
}
entry compute \"main\" main threads 1 1 1";
    let out = run(
        ir,
        [1; 3],
        &[("in", words(&[1, 2, 3, 4])), ("out", room(3))],
    );
    assert_eq!(out.words("out"), [4, 1, 3]);
}

/// The function has the address of the variable, as on the targets, so what it leaves out is what was there before.
#[test]
fn an_output_parameter_starts_undefined_but_keeps_its_value() {
    let ir = "param @out: structured<uint, rw, c> in handle
fn f(%0/kept: inout ptr<local, uint>, %1/lost: out ptr<local, uint>) -> void {
  return
}
fn main() -> void {
  %0 = var : ptr<local, uint>
  %1 = var : ptr<local, uint>
  store %0, uint(1)
  store %1, uint(2)
  call f(%0, %1)
  %2 = load @out : structured<uint, rw, c>
  %3 = buf_ptr %2, uint(0) : ptr<storage, uint>
  %4 = load %0 : uint
  store %3, %4
  %5 = buf_ptr %2, uint(1) : ptr<storage, uint>
  %6 = load %1 : uint
  store %5, %6
  return
}
entry compute \"main\" main threads 1 1 1";
    let out = run(ir, [1; 3], &[("out", room(2))]);
    assert_eq!(out.words("out"), [1, 2]);
    assert_eq!(events(&out), [(Event::Undefined, 1)]);
}

#[test]
fn a_pointer_that_outlives_its_variable_points_nowhere() {
    let ir = "param @out: structured<uint, rw, c> in handle
fn f() -> ptr<local, uint[100]> {
  %0 = var : ptr<local, uint[100]>
  return %0
}
fn main() -> void {
  %0 = call f() : ptr<local, uint[100]>
  %1 = elem_ptr %0, uint(99) : ptr<local, uint>
  store %1, uint(5)
  %2 = load %1 : uint
  %3 = load @out : structured<uint, rw, c>
  %4 = buf_ptr %3, uint(0) : ptr<storage, uint>
  store %4, %2
  return
}
entry compute \"main\" main threads 1 1 1";
    let out = run(ir, [1; 3], &[("out", words(&[7]))]);
    assert_eq!(out.words("out"), [0]);
    let expected = [(Event::WriteOutside, 1), (Event::ReadOutside, 1)];
    assert_eq!(events(&out), expected);
}

#[test]
fn values_without_contents_take_no_time() {
    let ir = "struct None { }
param @out: structured<uint, rw, c> in handle
fn main() -> void {
  %0 = var : ptr<local, $None[4000000000]>
  %1 = load %0 : $None[4000000000]
  store %0, %1
  store %0, zero<$None[4000000000]>
  return
}
entry compute \"main\" main threads 1 1 1";
    let out = run(ir, [1; 3], &[("out", words(&[7]))]);
    assert_eq!(out.words("out"), [7]);
}
