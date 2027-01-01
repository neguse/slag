//! Words that mean nothing where they stand. Programs with them compile to the same code as without them, and a warning says so.

use crate::common::*;
use slag::base::{List, Severity};
use slag::ir::{Lang, Platform};
use slag::{Code, CodeTarget, Status, Target};

/// The code of a shader and the numbers of its warnings.
fn compiled(source: &str) -> (String, Vec<String>) {
    let source = format!("RWStructuredBuffer<float> o;\n{source}");
    let mut r = request("a.slang");
    r.targets = List::from([Target::Code(CodeTarget::new(Platform::new(Lang::Hlsl)))]);
    let answer = session(&[("a.slang", &source)]).compile(&r);
    assert_eq!(answer.status, Status::Ok, "{source}\n{}", pages(&answer));
    let Code::Text(code) = &answer.outputs[0].code[0] else {
        panic!("HLSL is a text");
    };
    let warnings = answer.messages.iter();
    let warnings = warnings.filter(|m| m.severity == Severity::Warning);
    let numbers = warnings.map(|m| m.code.as_str().into()).collect();
    (code.as_str().into(), numbers)
}

/// Puts each word in the place of the `@` and looks at the code and the new warnings.
fn change_nothing(source: &str, words: &str, warning: &str) {
    let (plain, known) = compiled(&source.replace('@', ""));
    for word in words.split_whitespace() {
        let (code, mut said) = compiled(&source.replace('@', word));
        assert_eq!(code, plain, "{word} in\n{source}");
        for k in &known {
            let at = said.iter().position(|s| s == k);
            said.remove(at.unwrap_or_else(|| panic!("{word} hides {k} in\n{source}")));
        }
        assert_eq!(said, [warning], "{word} in\n{source}");
    }
}

const ANYWHERE: &str = "__exported inline __prefix __postfix";
const PASSING: &str = "in out inout __ref __constref __borrow";
const MEMORY: &str = "volatile restrict readonly writeonly";

#[test]
fn words_before_several_variables_of_a_function() {
    let source = "[shader(\"compute\")] [numthreads(1, 1, 1)] void main(uint i : SV_GroupIndex)
    { @ float x, y; x = i; y = 2; x += y; o[0] = x + y; }";
    for words in [ANYWHERE, PASSING, MEMORY] {
        change_nothing(source, words, "E31201");
    }
    let words = "override uniform dynamic_uniform groupshared nointerpolation noperspective linear sample centroid \
        pervertex coherent globallycoherent";
    change_nothing(source, words, "E31201");
}

#[test]
fn words_before_several_fields() {
    let source = "struct S { @ float x, y; }
    [shader(\"compute\")] [numthreads(1, 1, 1)] void main(uint i : SV_GroupIndex)
    { S s; s.x = i; s.y = 2; S t = s; t.x = 5; o[0] = s.x + t.x + t.y + sizeof(S); }";
    for words in [ANYWHERE, PASSING, MEMORY, "groupshared"] {
        change_nothing(source, words, "E31201");
    }
}

#[test]
fn words_before_several_global_variables() {
    let source = "@ float x, y;
    [shader(\"compute\")] [numthreads(1, 1, 1)] void main() { o[0] = x + y; }";
    change_nothing(source, ANYWHERE, "E31201");
    change_nothing(source, "override", "E31201");
    // The type and the variable are two declarations as well.
    let source = "@ struct S { float a; } x;
    [shader(\"compute\")] [numthreads(1, 1, 1)] void main() { o[0] = x.a; }";
    change_nothing(source, ANYWHERE, "E31201");
    change_nothing(source, "override", "E31201");
}
