//! What functions need from a target, and which case of a switch a target takes.

mod common;

use common::*;
use slag::base::List;
use slag::ir::{Lang, Platform, Stage};
use slag::{Code, CodeTarget, EntryRequest, Status, Target};

/// The code for the entry point `cs`, or for the functions with `export`, and the messages.
fn compiled(source: &str, entry: Option<Stage>, lang: Lang) -> (String, String) {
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
    let answer = session(&[("m.slang", source)]).compile(&r);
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
