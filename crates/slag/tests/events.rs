//! What the interpreter says about programs that do something without a meaning.

mod common;

use common::*;
use slag::Inputs;
use slag::base::Meter;
use slag::interp::{Event, Options};

/// Runs a program whose only parameters are the buffers with these names. They have 64 bytes.
///
/// Gives the kind of event that came first, its line, and how often it came.
fn events_with(source: &str, buffers: &[&str]) -> Vec<(Event, u32, u64)> {
    let answer = session(&[("test.slang", source)]).compile(&request_to_run("test.slang"));
    let program = answer.outputs[0].program.as_ref();
    let program = program.unwrap_or_else(|| panic!("{}", pages(&answer)));
    let mut inputs = Inputs::new(&answer.outputs[0], 0).unwrap();
    for name in buffers {
        inputs.buffer(name, &[0; 64], 0, None).unwrap();
    }
    let report = inputs.run([1; 3], &Options::default(), &mut Meter::unlimited());
    let report = report.unwrap_or_else(|f| panic!("{:?}", program.explain(&f)));
    let place = |e: &slag::interp::Count| program.place(e.first).line;
    let found = report.events.iter();
    found.map(|e| (e.event, place(e), e.times)).collect()
}

fn events(source: &str) -> Vec<(Event, u32, u64)> {
    events_with(source, &[])
}

const FUNCTIONS: &str = "
void put(inout float f) { f = 1; }
void put(inout float2 f) { f = 1; }
void put(inout int i) { i = 1; }
void add(inout float f) { f += 1; }
void leave(inout float f) { }
struct Pair { float a, b; int low : 4; int high : 4; }
";

#[test]
fn a_function_can_set_a_part_of_a_variable_that_has_no_content() {
    for part in [
        "float x[2]; put(x[1]); printf(\"%g\", x[1]);",
        "float3 x; put(x.y); printf(\"%g\", x.y);",
        "float3 x; put(x.zx); printf(\"%g\", x.z);",
        "float3 x[2]; put(x[1].zx); printf(\"%g\", x[1].z);",
        "Pair x; put(x.b); printf(\"%g\", x.b);",
        "Pair x; put(x.high); printf(\"%d\", x.high);",
        "float2x2 x; put(x[0][1]); printf(\"%g\", x[0][1]);",
        "float2x2 x; put(x._12); printf(\"%g\", x._12);",
        "float2x2 x; put(x._12_21); printf(\"%g\", x._12);",
        "float3 x; leave(x.y);",
        "float x[2]; leave(x[1]);",
    ] {
        let source = format!("{FUNCTIONS}[numthreads(1, 1, 1)] void main() {{ {part} }}");
        assert_eq!(events(&source), [], "{part}");
    }
}

#[test]
fn looking_at_a_part_without_content_is_an_event_where_it_happens() {
    let in_function = 5;
    let in_main = 10;
    for (part, line) in [
        ("float x[2]; add(x[1]);", in_function),
        ("float3 x; add(x.y);", in_function),
        ("Pair x; add(x.b);", in_function),
        ("float2x2 x; add(x._12);", in_function),
        ("float x[2]; leave(x[1]);\nprintf(\"%g\", x[1]);", in_main),
        ("float3 x; leave(x.y);\nprintf(\"%g\", x.y);", in_main),
    ] {
        let source = format!("{FUNCTIONS}[numthreads(1, 1, 1)] void main() {{\n{part} }}");
        assert_eq!(events(&source), [(Event::Undefined, line, 1)], "{part}");
    }
}

#[test]
fn a_number_that_the_new_type_cannot_hold_is_an_event() {
    let run = |part: &str| {
        let source = format!(
            "static float below = -0.5, zero = 0, one = 1;
            [numthreads(1, 1, 1)] void main() {{
            {part} }}"
        );
        events(&source)
    };
    for part in [
        "printf(\"%u\", uint(-one));",
        "printf(\"%d\", int(one / zero));",
        "printf(\"%d\", int(zero / zero));",
        "printf(\"%d\", int(2147483648.0 * one));",
        "printf(\"%u\", uint2(4294967296.0 * one, one).x);",
        "printf(\"%u\", uint16_t(65536 * one));",
        "printf(\"%u\", uint(-2.0));",
    ] {
        assert_eq!(run(part), [(Event::Undefined, 3, 1)], "{part}");
    }
    // What is behind the point does not count, and a truth value only asks whether the number is zero.
    for part in [
        "printf(\"%u\", uint(below));",
        "printf(\"%d\", int(-2147483648.0 * one));",
        "printf(\"%u\", uint(4294967040.0 * one));",
        "printf(\"%u\", uint16_t(65535.5 * one));",
        "printf(\"%d\", bool(-one) ? 1 : 0);",
        "printf(\"%g\", half(-one));",
    ] {
        assert_eq!(run(part), [], "{part}");
    }
}

#[test]
fn limits_in_the_wrong_order_are_an_event() {
    let run = |part: &str| {
        let source = format!(
            "static int one = 1; static float half = 0.5;
            [numthreads(1, 1, 1)] void main() {{
            {part} }}"
        );
        events(&source)
    };
    for part in [
        "printf(\"%d\", clamp(one, 5, one * 4));",
        "printf(\"%u\", clamp(uint(one), 0xffffffff, uint(one)));",
        "printf(\"%g\", clamp(half, half, 0));",
        "printf(\"%g\", clamp(float2(half), float2(0, 1), float2(half)).y);",
    ] {
        assert_eq!(run(part), [(Event::Undefined, 3, 1)], "{part}");
    }
    for part in [
        "printf(\"%d\", clamp(one, -5, one));",
        "printf(\"%u\", clamp(uint(one), 0, 0xffffffff));",
        "printf(\"%g\", clamp(half, half, half));",
    ] {
        assert_eq!(run(part), [], "{part}");
    }
}

#[test]
fn a_quotient_that_the_type_cannot_hold_is_an_event() {
    let run = |part: &str| {
        let source = format!(
            "static int one = 1;
            [numthreads(1, 1, 1)] void main() {{
            {part} }}"
        );
        events(&source)
    };
    for part in [
        "printf(\"%d\", int(0x80000000 * one) / -one);",
        "printf(\"%d\", int(0x80000000 * one) % -one);",
        "printf(\"%d\", (int2(one, 0x80000000 * one) / -one).x);",
        "printf(\"%d\", int(int16_t(-0x8000 * one) / int16_t(-one)));",
        "printf(\"%d\", int(int64_t(-0x7fffffffffffffffL - one) / int64_t(-one)));",
    ] {
        assert_eq!(run(part), [(Event::Undefined, 3, 1)], "{part}");
    }
    for part in [
        "printf(\"%d\", int(0x80000000 * one) / (one * 2));",
        "printf(\"%d\", int(0x80000001 * one) / -one);",
        "printf(\"%u\", 0x80000000 / uint(-one));",
    ] {
        assert_eq!(run(part), [], "{part}");
    }
}

#[test]
fn a_place_between_the_numbers_of_a_raw_buffer_is_an_event() {
    let run = |part: &str| {
        let source = format!(
            "groupshared uint two; RWByteAddressBuffer b;
            [numthreads(1, 1, 1)] void main() {{ two = 2;
            {part} }}"
        );
        events_with(&source, &["b"])
    };
    for part in [
        "printf(\"%u\", b.Load(two));",
        "printf(\"%u\", b.Load2(two + 4).y);",
        "printf(\"%u\", b.Load<uint16_t>(two + 1));",
        "printf(\"%u\", b.Load<uint64_t>(two + 4));",
        "b.Store(two, 1);",
        "b.Store<float4>(two * 3, 1);",
        "b.InterlockedAdd(two, 1);",
    ] {
        assert_eq!(run(part), [(Event::Undefined, 3, 1)], "{part}");
    }
    for part in [
        "printf(\"%u\", b.Load(two * 2));",
        "printf(\"%u\", b.Load<uint16_t>(two));",
        "printf(\"%u\", b.Load<uint8_t>(two + 1));",
        "printf(\"%u\", b.Load<uint64_t>(two * 2));",
        "b.Store2(two * 6, 1);",
        "b.InterlockedAdd(two * 4, 1);",
    ] {
        assert_eq!(run(part), [], "{part}");
    }
}
