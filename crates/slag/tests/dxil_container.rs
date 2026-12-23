//! What a container with DXIL says about its shader, and which shaders Direct3D cannot have.

mod common;

use slag::base::Text;
use slag::emit::dxil;
use slag::ir::{Lang, Platform, Stage};
use slag::{Answer, Code, CodeTarget, EntryRequest, Profile, Target};

/// Compiles the function `main` for a shader model `6.minor`, or for the oldest one that is enough.
fn compile(source: &str, stage: Stage, minor: Option<u8>) -> Answer {
    let mut request = common::request("main.slang");
    request.entries.push(EntryRequest {
        module: 0,
        name: Text::from("main"),
        stage: Some(stage),
        arguments: Default::default(),
    });
    let mut platform = Platform::new(Lang::Dxil);
    let mut profile = None;
    if let Some(minor) = minor {
        platform.version = (6, minor);
        profile = Profile::named(&format!("sm_6_{minor}"));
    }
    let mut target = CodeTarget::new(platform);
    target.profile = profile;
    request.targets = [Target::Code(target)].into();
    common::session(&[("main.slang", source)]).compile(&request)
}

/// The module as text, and the features of the hardware that the container asks for.
fn accepted(source: &str, stage: Stage, minor: Option<u8>) -> (String, u64) {
    let answer = compile(source, stage, minor);
    let [Code::Dxil(container)] = &answer.outputs[0].code[..] else {
        panic!("{}", common::pages(&answer));
    };
    let module = dxil::read(dxil::container::bitcode(container).unwrap()).unwrap();
    let parts = dxil::container::unpack(container).unwrap();
    let features = parts.iter().find(|p| &p.0 == b"SFI0").unwrap().1;
    let features = u64::from_le_bytes(features.try_into().unwrap());
    (dxil::print(&module).to_string(), features)
}

fn model(assembly: &str) -> &str {
    let line = assembly.lines().find(|l| l.contains("s\", i32 6, i32 "));
    line.unwrap().split(" = ").nth(1).unwrap()
}

const HEAPS: &str = "
RWStructuredBuffer<float4> colors;
[numthreads(4, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    Texture2D<float4> t = ResourceDescriptorHeap[NonUniformResourceIndex(id.y)];
    SamplerState s = SamplerDescriptorHeap[id.z];
    colors[id.x] = t.SampleLevel(s, float2(0.5), 0);
}
";

#[test]
fn descriptors_from_the_heaps_are_taken_by_their_numbers() {
    let (text, features) = accepted(HEAPS, Stage::Compute, None);
    assert_eq!(model(&text), "!{!\"cs\", i32 6, i32 6}");
    let calls: Vec<&str> = text
        .lines()
        .filter(|l| l.contains("= call") && l.contains("createHandleFromHeap"))
        .map(|l| l.split(')').next().unwrap())
        .collect();
    assert_eq!(calls.len(), 2);
    // The last two operands choose the heap of the samplers and allow numbers that are not uniform.
    assert!(calls.iter().any(|c| c.ends_with("i1 false, i1 true")));
    assert!(calls.iter().any(|c| c.ends_with("i1 true, i1 false")));
    assert_eq!(features & 0x600_0000, 0x600_0000);
    // Only the buffer has a register, so nothing else is in the lists of the resources.
    assert!(text.contains("!\"colors\"") && !text.contains("!\"__slang_resource_heap\""));
    let answer = compile(HEAPS, Stage::Compute, Some(5));
    assert_eq!(common::codes(&answer), ["E41013"]);
}
