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

const MAIN: &str = "[shader(\"compute\")] [numthreads(1, 1, 1)] void main(uint i : SV_GroupIndex)";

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

/// Only `static` variables belong to the program, so the others stay what they are.
#[test]
fn words_of_ray_tracing_without_static() {
    let attributes = "[__vulkanRayPayload] [__vulkanRayPayload(1)] [__vulkanCallablePayload] [__vulkanHitObjectAttributes] \
        [__vulkanHitAttributes]";
    let sources = [
        format!(
            "struct S {{ @ float x; float y; }}; {MAIN} {{ S s; s.x = i; s.y = 2; o[0] = s.x + sizeof(S); }}"
        ),
        format!(
            "struct S {{ int a; @ property int p {{ get {{ return a; }} }} }}; {MAIN} {{ S s; s.a = i; o[0] = s.p; }}"
        ),
        format!("struct S {{ float a; }}; @ ConstantBuffer<S> b; {MAIN} {{ o[0] = b.a; }}"),
        format!("@ cbuffer C {{ float x; }} {MAIN} {{ o[0] = x; }}"),
        format!("float f(@ float x) {{ return x * x; }} {MAIN} {{ o[0] = f(i); }}"),
        format!("{MAIN} {{ @ float x = i; x += 1; o[0] = x; }}"),
    ];
    for source in sources {
        change_nothing(&source, "hitAttributeEXT", "E31201");
        if !source.contains("property") {
            change_nothing(&source, attributes, "E31002");
        }
    }
    let source = format!("@ float x; {MAIN} {{ o[0] = x; }}");
    change_nothing(&source, "hitAttributeEXT", "E31201");
    change_nothing(&source, attributes, "E31002");
}

#[test]
fn the_word_for_global_variables_at_others() {
    let sources = [
        format!(
            "struct S {{ @ float x; float y; }}; {MAIN} {{ S s; s.x = i; s.y = 2; S t = s; t.x = 5; o[0] = s.x + t.x; }}"
        ),
        format!("float f(@ float x) {{ return x * x; }} {MAIN} {{ o[0] = f(i); }}"),
        format!("{MAIN} {{ @ float x = i; x += 1; o[0] = x; }}"),
        format!("cbuffer C {{ @ float x; float y; }}; {MAIN} {{ o[0] = x + y; }}"),
    ];
    for source in sources {
        change_nothing(&source, "__global", "E31201");
    }
}

#[test]
fn words_before_labels_and_statements() {
    let sources = [
        format!(
            "{MAIN} {{ float r = 0; switch (i) {{ @ case 1: r = 2; break; default: r = 3; }} o[0] = r; }}"
        ),
        format!(
            "{MAIN} {{ float r = 0; switch (i) {{ case 0: @ case 1: r = 2; break; case 2: r = 3; }} o[0] = r; }}"
        ),
        format!(
            "{MAIN} {{ float r = 0; switch (i) {{ case 1: r = 2; break; @ default: r = 3; }} o[0] = r; }}"
        ),
        format!("{MAIN} {{ @ o[0] = i; }}"),
        format!("{MAIN} {{ @ if (i > 1) {{ o[0] = i; }} }}"),
        format!("{MAIN} {{ o[0] = i; @ return; }}"),
    ];
    for source in sources {
        change_nothing(&source, ANYWHERE, "E31201");
        change_nothing(&source, "[nonsense]", "E31000");
    }
}

/// To upstream, the order of a matrix belongs to the type only where the type follows the word.
#[test]
fn the_order_of_a_matrix_before_other_types() {
    let source = format!("@ var g : float; {MAIN} {{ o[0] = g; }}");
    change_nothing(&source, "row_major column_major", "E39026");
    change_nothing(
        &source.replace("var", "let"),
        "row_major column_major",
        "E39026",
    );
    let (first, _) = compiled(&format!(
        "unorm column_major float4x4 g; {MAIN} {{ o[0] = g[0][1]; }}"
    ));
    let (last, _) = compiled(&format!(
        "column_major unorm float4x4 g; {MAIN} {{ o[0] = g[0][1]; }}"
    ));
    let (other, _) = compiled(&format!("unorm float4x4 g; {MAIN} {{ o[0] = g[0][1]; }}"));
    assert_eq!(first, last);
    assert_ne!(first, other);
}

/// An attribute with more arguments than it takes says nothing at all, not what the first ones say.
#[test]
fn attributes_that_upstream_ignores_as_a_whole() {
    let block = format!(
        "struct S {{ float x; @ float y; }}; ConstantBuffer<S> b; {MAIN} {{ o[0] = b.y; }}"
    );
    change_nothing(&block, "[[vk::offset(64,1)]]", "E39999");
    let buffer = format!("@ RWStructuredBuffer<float> b; {MAIN} {{ o[0] = b[1]; }}");
    change_nothing(
        &buffer,
        "[[vk::binding(6,2,1)]] [[vk::binding(x,y,z)]]",
        "E39999",
    );
    let sizes = format!(
        "@ float f(float x) {{ return x * x; }} [Differentiable] float g(float x) {{ return no_diff f(x) * x; }} {MAIN} {{ o[0] = fwd_diff(g)(diffPair(i, 1.0)).d; }}"
    );
    change_nothing(&sizes, "[ForwardDerivative(sizeof(int))]", "E31148");
    change_nothing(&sizes, "[OverloadRank] [OverloadRank()]", "E31001");
    change_nothing(&sizes, "[OverloadRank(5,1)]", "E39999");
}

/// Of these, upstream reads the first ones.
#[test]
fn arguments_that_are_too_many() {
    let plain = format!("[WaveSize(4)] {MAIN} {{ o[0] = WaveGetLaneCount(); }}");
    let (plain, _) = compiled(&plain);
    for more in ["4, 5", "4, 1, 1", "4, \"text\"", "4, i"] {
        let (code, said) = compiled(&format!(
            "[WaveSize({more})] {MAIN} {{ o[0] = WaveGetLaneCount(); }}"
        ));
        assert_eq!(code, plain, "{more}");
        assert_eq!(said, ["E31103"], "{more}");
    }
}

/// What is left of this size is far beyond the limit, and laying out a value of that size would not end.
#[test]
fn sizes_of_interface_values_beyond_32_bits() {
    let source = format!(
        "@ interface I {{ float f(); }}
        struct A : I {{ float x; float f() {{ return x; }} }}
        struct B : I {{ float x, y; float f() {{ return x * y; }} }}
        {MAIN} {{ I g; if (i == 1) {{ A a; a.x = 1; g = a; }} else {{ B b; b.x = 2; b.y = i; g = b; }} o[0] = g.f(); }}"
    );
    change_nothing(&source, "[anyValueSize(-3000000000)]", "E40016");
    let (eight, _) = compiled(&source.replace('@', "[anyValueSize(8)]"));
    let (code, said) = compiled(&source.replace('@', "[anyValueSize(-4294967288)]"));
    assert_eq!(code, eight);
    assert_eq!(said, ["E40016"]);
}
