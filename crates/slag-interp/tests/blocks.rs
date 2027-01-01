//! What the instructions of a `spirv_asm` block become.

use slag_base::{Diags, List, Names};
use slag_interp::{has_blocks, translate};
use slag_ir::*;

/// The body of a function whose blocks have been replaced, and what was said about them.
fn translated(params: &str, body: &str) -> (String, String) {
    let text = format!(
        "fn f({params}) -> void {{\n{body}\n  return\n}}\nentry compute \"f\" f threads 1 1 1\n"
    );
    let mut names = Names::new();
    let mut m: Module<Mono> = parse(&text, &mut names).unwrap();
    let problems = verify(&m, &names);
    assert!(problems.is_empty(), "{problems:#?}");
    assert!(has_blocks(&m));
    let mut diags = Diags::new();
    let all: List<FuncId> = m.funcs.ids().collect();
    translate(&mut m, &all, &mut names, &mut diags);
    assert!(!has_blocks(&m));
    let problems = verify(&m, &names);
    let text = print(&m, &names).to_string();
    assert!(problems.is_empty(), "{problems:#?}\n{text}");
    let lines = text.lines().skip(1).take_while(|l| *l != "}");
    let body = lines.map(|l| format!("{}\n", l.trim())).collect();
    let said = diags.iter().map(|d| format!("{} {}\n", d.code, d.message));
    (body, said.collect())
}

fn show(params: &str, body: &str) -> String {
    let (text, said) = translated(params, body);
    assert_eq!(said, "");
    text
}

fn expect(text: &str, wanted: &str) {
    let lines = wanted.lines().map(str::trim).filter(|l| !l.is_empty());
    let wanted: String = lines.map(|l| format!("{l}\n")).collect();
    assert_eq!(text, wanted);
}

#[test]
fn signs_are_those_of_the_instruction() {
    let text = show(
        "%0: int, %1: uint, %2: inout ptr<local, int>, %3: inout ptr<local, uint>",
        r#"%4 = asm "%a = OpUDiv $$0 $1 $2; %b = OpSLessThan $$3 %a $2; result = OpSelect $$0 %b $1 $2" undef<int>, %0, %1, undef<bool> : int
        %5 = asm "%a = OpShiftRightLogical $$0 $0 $1; result = OpExtInst $$1 glsl450 74 %a" %0, %1 : uint
        store %2, %4
        store %3, %5"#,
    );
    expect(
        &text,
        "
        %4 = bitcast %0 : uint
        %5 = div %4, %1 : uint
        %6 = bitcast %5 : int
        %7 = bitcast %1 : int
        %8 = lt %6, %7 : bool
        %9 = bitcast %1 : int
        %10 = select %8, %0, %9 : int
        %11 = bitcast %0 : uint
        %12 = shr %11, %1 : uint
        %13 = bitcast %12 : int
        %14 = firstbithigh %13 : uint
        store %2, %10
        store %3, %14
        return
        ",
    );
}

#[test]
fn places_are_found_step_by_step() {
    let text = show(
        "%0: inout ptr<local, float3[4]>, %1: int",
        r#"asm "%c = OpConstant $$0 2; %p = OpTypePointer 7 $$1; %y = OpAccessChain %p &2 $3 %c; %v = OpLoad $$1 %y; %w = OpAtomicFAddEXT $$1 %y #1 #0 %v; OpStore %y %w 1" undef<int>, undef<float>, %0, %1"#,
    );
    expect(
        &text,
        "
        %2 = elem_ptr %0, %1 : ptr<local, float3>
        %3 = elem_ptr %2, int(2) : ptr<local, float>
        %4 = load %3 : float
        %5 = atomic.add.device %3, %4 : float
        store %3, %5
        return
        ",
    );
}

#[test]
fn texels_have_four_numbers() {
    let text = show(
        "%0: tex<2d, float2>, %1: sampler, %2: tex<2d, half2, rw>, %3: float2, %4: int2",
        r#"%5 = asm "%t = OpTypeSampledImage image_type(0); %s = OpSampledImage %t $0 $1; %v = OpImageSampleImplicitLod sampled_type(2) %s $2; result = truncate $$2 sampled_type(2) %v" %0, %1, %3 : float2
        asm "OpImageWrite $0 $1 texel(2)" %2, %4, %5
        asm "%v = OpImageFetch sampled_type(1) $0 $2 2 #3; OpImageWrite $3 $2 %v" %0, undef<float2>, %4, %2"#,
    );
    expect(
        &text,
        "
        %5 = tex_sample %0, %1, %3 : float2
        %6 = make %5, undef<float>, undef<float> : float4
        %7 = swizzle.xy %6 : float2
        %8 = make %7, undef<float>, undef<float> : float4
        %9 = cast %8 : half4
        tex_store %2, %4, %9
        %10 = tex_load %0, %4, uint(3) : float2
        %11 = make %10, undef<float>, undef<float> : float4
        %12 = cast %11 : half4
        tex_store %2, %4, %12
        return
        ",
    );
}

#[test]
fn threads_meet() {
    let text = show(
        "%0: bool, %1: int, %2: inout ptr<local, uint4>",
        r#"%3 = asm "%s = OpGroupNonUniformSMax $$0 #3 1 $1; %c = OpGroupNonUniformUMin $$0 #3 3 %s #4; result = OpGroupNonUniformBallot $$2 #3 $3" undef<int>, %1, undef<uint4>, %0 : uint4
        asm "OpControlBarrier #2 #2 #264; OpMemoryBarrier #1 #72; OpMemoryBarrier #5 #2120" 
        store %2, %3"#,
    );
    expect(
        &text,
        "
        %3 = wave.inclusive_max %1 : int
        %4 = bitcast %3 : uint
        %5 = wave.min %4, uint(4) : uint
        %6 = bitcast %5 : int
        %7 = wave.ballot %0 : uint4
        barrier.sync.shared
        barrier.buffers.device
        barrier.buffers.images.device
        store %2, %7
        return
        ",
    );
}

#[test]
fn what_has_no_counterpart_is_named() {
    for (line, name) in [
        ("%a = OpTypeStruct $$0", "OpTypeStruct"),
        ("%a = OpIAdd $$0 $0 $1", "OpIAdd"),
        ("%a = OpFAdd $$0 $1 #1", "OpFAdd"),
        ("%a = OpCompositeExtract $$0 $2 3", "OpCompositeExtract"),
        (
            "%a = OpCompositeConstruct $$2 $0 $0",
            "OpCompositeConstruct",
        ),
        ("%a = OpLoad $$0 builtin(15,0)", "OpLoad"),
        ("%a = OpAtomicSMin $$3 &4 #1 #0 #1", "OpAtomicSMin"),
        ("%a = OpSpecConstant $$0 1", "OpSpecConstant"),
        ("OpExecutionMode entry_point 17 1 1 1", "OpExecutionMode"),
        ("OpDecorate $0 39 0", "OpDecorate"),
        ("%a = OpExtInst $$0 glsl450 76 $0", "OpExtInst"),
        ("OpControlBarrier #1 #1 #0", "OpControlBarrier"),
        ("%a = truncate $$2 $$0 $0", "'__truncate'"),
    ] {
        let code = format!("asm \"{line}\" %0, undef<bool>, %1, undef<uint>, %2");
        let (text, said) = translated("%0: float, %1: float3, %2: inout ptr<local, uint>", &code);
        let wanted =
            format!("S0001 slag does not support {name} with these operands on the CPU yet\n");
        assert_eq!(said, wanted, "{line}");
        assert_eq!(text, "return\n", "{line}");
    }
}

/// Only tools read what such an instruction says, and the program must not go on with a number that nobody has written.
#[test]
fn a_result_without_a_value_ends_the_run() {
    let code = "%1 = asm \"%s = OpExtInstImport 'NonSemantic.Notes'; result = OpExtInst $$0 %s 7 $0\" %0 : float";
    let (_, said) = translated("%0: float", code);
    let wanted = "S0001 slag does not support such a result of 'spirv_asm' on the CPU yet\n";
    assert_eq!(said, wanted);
    let idle = "asm \"%s = OpExtInstImport 'NonSemantic.Notes'; %n = OpExtInst $$1 %s 7 $0\" %0, undef<float>";
    let (_, said) = translated("%0: float", idle);
    assert_eq!(said, "");
}
