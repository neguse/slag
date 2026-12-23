//! Somebody writes a shader one character at a time, and the server answers after each of them.

mod common;

use common::{Editor, about};
use slag_lsp::Json;

const MAIN: &str = "/work/main.slang";

const SHADER: &str = r#"import light;

/// What a surface does with light.
interface IMaterial
{
    associatedtype Data;
    float3 shade<let N : int>(Light lights[N], float3 normal);
}

struct Matte<T : __BuiltinFloatingPointType> : IMaterial
{
    typedef float4 Data;
    float3 color = float3(1, 0.5, 0);
    __init(float3 c) { this.color = c; }
    float3 shade<let N : int>(Light lights[N], float3 normal)
    {
        float3 sum = {};
        for (int i = 0; i < N; i++)
            sum += lights[i].power * max(0, dot(normal, lights[i].dir));
        return sum * color; /* äöü 😀 */
    }
    property float brightness { get { return length(color); } }
}

extension Light { float3 half() { return power * .5f; } }

#if defined(FAST) && 1
#define COUNT 2
#else
#define COUNT 4
#endif

struct Params { float3 normal; uint kind; };
ConstantBuffer<Params> params;
[vk::binding(0, 1)] RWStructuredBuffer<float4> output : register(u0);

func apply(f : functype(float)->float, x : float) -> float { return f(x); }

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    Light lights[COUNT];
    let m = Matte<float>(float3(1, 1, 1));
    if (let n = Optional<int>(3)) lights[0].power = n;
    switch (params.kind)
    {
    case 0: lights[1] = {}; break;
    default: return;
    }
    var c = m.shade<COUNT>(lights, params.normal) + apply((float x) => x * 2, 1);
    output[id.x] = float4(c, m.brightness);
}
"#;

const LIGHT: &str =
    "module light;\npublic struct Light { public float3 power; public float3 dir; }\n";

/// The questions that an editor asks while somebody writes.
const QUESTIONS: [&str; 10] = [
    "completion",
    "hover",
    "signatureHelp",
    "semanticTokens/full",
    "documentSymbol",
    "inlayHint",
    "definition",
    "documentHighlight",
    "codeAction",
    "prepareRename",
];

fn ask_everything(e: &mut Editor, text: &str, at: usize, questions: &[&str]) {
    let line = text[..at].matches('\n').count();
    let start = text[..at].rfind('\n').map_or(0, |n| n + 1);
    let character = text[start..at].encode_utf16().count();
    let place = format!(r#"{{"line":{line},"character":{character}}}"#);
    let range = format!(r#","range":{{"start":{place},"end":{place}}},"context":{{}}"#);
    for q in questions {
        let answer = e.ask_raw(&format!("textDocument/{q}"), &about(MAIN, &place, &range));
        let code = answer.at(&["error", "code"]).map(Json::to_string);
        // A refusal is an answer. A defect is not.
        let is_fine = matches!(code.as_deref(), None | Some("-32803"));
        assert!(is_fine, "{q} at {at}: {answer}\n{text}");
    }
}

fn editor() -> Editor {
    let mut e = Editor::new(&[("/work/light.slang", LIGHT)]);
    e.choose(r#"{"slang.inlayHints.deducedTypes":true,"slang.inlayHints.parameterNames":true}"#);
    e
}

#[test]
fn every_character_of_a_shader_gets_its_answers() {
    let mut e = editor();
    e.open(MAIN, "");
    let mut text = String::new();
    for (i, c) in SHADER.chars().enumerate() {
        text.push(c);
        e.write(MAIN, &text);
        // An editor asks for names after each character, and for the rest when it has time.
        let other = QUESTIONS[1 + i % (QUESTIONS.len() - 1)];
        ask_everything(&mut e, &text, text.len(), &["completion", other]);
        if i % 40 == 0 {
            e.wait();
        }
    }
    let nothing: Vec<String> = Vec::new();
    assert_eq!(e.mistakes(MAIN), nothing, "the finished shader is right");
}

#[test]
fn a_shader_without_one_of_its_characters_gets_its_answers() {
    let mut e = editor();
    e.open(MAIN, SHADER);
    for (i, (at, c)) in SHADER.char_indices().enumerate() {
        let text = [&SHADER[..at], &SHADER[at + c.len_utf8()..]].concat();
        e.write(MAIN, &text);
        let q = [QUESTIONS[i % QUESTIONS.len()]];
        ask_everything(&mut e, &text, at, &q);
    }
}
