//! What the interpreter says about programs that do something without a meaning.

mod common;

use common::*;
use slag::Inputs;
use slag::base::Meter;
use slag::interp::{Event, Options};

/// Runs a program without parameters. Gives the kind of event that came first, its line, and how often it came.
fn events(source: &str) -> Vec<(Event, u32, u64)> {
    let answer = session(&[("test.slang", source)]).compile(&request_to_run("test.slang"));
    let program = answer.outputs[0].program.as_ref();
    let program = program.unwrap_or_else(|| panic!("{}", pages(&answer)));
    let mut inputs = Inputs::new(&answer.outputs[0], 0).unwrap();
    let report = inputs.run([1; 3], &Options::default(), &mut Meter::unlimited());
    let report = report.unwrap_or_else(|f| panic!("{:?}", program.explain(&f)));
    let place = |e: &slag::interp::Count| program.place(e.first).line;
    let found = report.events.iter();
    found.map(|e| (e.event, place(e), e.times)).collect()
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
