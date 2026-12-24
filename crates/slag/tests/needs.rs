//! What functions need from a target, and which case of a switch a target takes.

mod common;

use common::*;
use slag::base::List;
use slag::ir::{Lang, Platform, Stage};
use slag::{Answer, Code, CodeTarget, EntryRequest, Status, Target};

/// The answer for the entry point `cs`, or for the functions with `export`.
fn answer(source: &str, entry: Option<Stage>, lang: Lang) -> Answer {
    let mut r = request("m.slang");
    r.entries.extend(entry.map(|stage| EntryRequest {
        module: 0,
        name: text("cs"),
        stage: Some(stage),
        arguments: List::new(),
    }));
    let mut t = CodeTarget::new(Platform::new(lang));
    t.library = entry.is_none();
    r.targets = List::from([Target::Code(t)]);
    // The module for rays comes with slag, so there is nothing to ask the host for.
    r.complete = true;
    r.experimental = true;
    session(&[("m.slang", source)]).compile(&r)
}

/// The code of an answer without mistakes, and the messages.
fn compiled(source: &str, entry: Option<Stage>, lang: Lang) -> (String, String) {
    let answer = answer(source, entry, lang);
    assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
    let Code::Text(code) = &answer.outputs[0].code[0] else {
        panic!("the target has no text");
    };
    (code.as_str().into(), pages(&answer))
}

/// Each `[require]` names other targets, and together they are all that the function works on.
#[test]
fn a_function_can_name_its_targets_one_by_one() {
    let source = "[require(spirv)]
[require(metal)]
float only()
{
    __target_switch
    {
    case spirv: return 1.5;
    case metal: return 2.5;
    }
}
RWStructuredBuffer<float> o;
[shader(\"compute\")] [numthreads(1, 1, 1)] void cs() { o[0] = only(); }";
    let (code, messages) = compiled(source, Some(Stage::Compute), Lang::Metal);
    assert!(code.contains("2.5"), "{code}");
    assert_eq!(messages, "");
}

/// Metal has no shaders for the hits of rays, but functions that other code calls there.
#[test]
fn an_exported_function_can_need_a_stage_that_metal_has_no_shaders_for() {
    let source =
        "[require(metal, closesthit)] export public float twice(float x) { return x * 2; }";
    let (code, messages) = compiled(source, None, Lang::Metal);
    assert!(code.contains("twice"), "{code}");
    assert_eq!(messages, "");
}

/// What the library lacks for a target is said where the program asks for it, also when it uses only a part of the value.
#[test]
fn a_getter_of_the_library_is_wrong_at_its_name() {
    let source = "import slang.raytracing.portable;
struct Trace : rt::ITraceContext
{
    typealias AccelerationStructure = rt::AccelerationStructure;
    typealias Motion = rt::NoMotion;
}
struct Hit : rt::IHitContext
{
    typealias TraceContext = Trace;
    typealias Payload = void;
    typealias Primitive = rt::BoundingBoxPrimitive<float2>;
    typealias Record = void;
}
[require(closesthit)] export float start(rt::ClosestHitInput<Hit> input)
{
    return input.objectSpaceRay.Origin.x;
}";
    let answer = answer(source, None, Lang::Metal);
    assert_eq!(answer.status, Status::Failed);
    let page = pages(&answer);
    assert!(page.contains("error[E41400]"), "{page}");
    assert!(page.contains("m.slang:16:18\n"), "{page}");
    assert!(
        page.contains("the assertion is in the library's '"),
        "{page}"
    );
}
