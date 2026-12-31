//! What a text can say and no expanded program does, one rule at a time.
//!
//! The passes and the emitters rely on every rule here without looking again, so what breaks one of them would end in a panic or in wrong code.

use slag_base::Names;
use slag_ir::*;

/// What the verifier says about a text that can be read.
fn problems_of(source: &str) -> String {
    let mut names = Names::new();
    let m: Module<Mono> = parse(source, &mut names).unwrap_or_else(|e| panic!("{e}\n{source}"));
    let problems = verify(&m, &names);
    problems.iter().map(|p| format!("{p}\n")).collect()
}

/// The first is a program, and the second breaks a rule by the change alone.
fn differ(good: &str, bad: &str, problem: &str) {
    let said = problems_of(good);
    assert!(said.is_empty(), "{good}\n{said}");
    let said = problems_of(bad);
    assert!(said.contains(problem), "{bad}\n{said}");
}

/// Everything that the instructions below work on.
const VALUES: &str = "
struct Pair { a: float, b: float }
param @flat: tex<2d, float4> in handle
shared @sum: uint in shared
fn use(%0/f: float, %1/f2: float2, %2/f3: float3, %3/f4: float4, %4/b: bool, %5/b3: bool3, %6/i: int, %7/i2: int2, %8/i3: int3, %9/u: uint, %10/u2: uint2, %11/u4: uint4, %12/square: float3x3, %13/wide: int3x3, %14/flags: bool3x3, %15/pair: $Pair, %16/kept: ptr<device, uint>, %17/own: ptr<local, uint>, %18/tex: tex<2d, float4>, %19/s: sampler, %20/cube: tex<cube, float4>, %21/image: tex<2d, uint, rw>, %22/many: tex<2d, float4, ms>, %23/list: structured<float, ro, target>, %24/raw: bytes<rw>, %25/ends: structured<uint, append, target>, %26/hit: ptr<local, hitobject>, %27/words: uint2x2, %28/feedback: tex<2d, float4, min_mip>, %29/layers: tex<2d, float4, array>) -> void {
  INSTRUCTION
  return
}
";

fn instruction(good: &str, bad: &str) {
    let whole = |i: &str| VALUES.replace("INSTRUCTION", i);
    let made = bad.split_once(" = ").filter(|_| bad.starts_with('%'));
    let name = made.map_or(bad, |(_, made)| made).split([' ', '.']).next();
    let problem = format!("function use: wrong operands: {} ", name.unwrap());
    differ(&whole(good), &whole(bad), &problem);
}

#[test]
fn mathematics_works_on_numbers_that_it_is_made_for() {
    for (good, bad) in [
        ("%30 = ldexp %2, %8 : float3", "%30 = ldexp %2, %5 : float3"),
        (
            "%30, %31 = modf %0 : float, float",
            "%30, %31 = modf %6 : int, int",
        ),
        (
            "%30, %31 = frexp %0 : float, int",
            "%30, %31 = frexp %6 : int, int",
        ),
        ("%30 = dot %8, %8 : int", "%30 = dot %5, %5 : bool"),
        ("%30 = cross %2, %2 : float3", "%30 = cross %5, %5 : bool3"),
        (
            "%30 = distance %2, %2 : float",
            "%30 = distance %12, %12 : float",
        ),
        ("%30 = normalize %2 : float3", "%30 = normalize %8 : int3"),
        (
            "%30 = normalize %2 : float3",
            "%30 = normalize %12 : float3x3",
        ),
        (
            "%30 = reflect %2, %2 : float3",
            "%30 = reflect %8, %8 : int3",
        ),
        (
            "%30 = faceforward %2, %2, %2 : float3",
            "%30 = faceforward %5, %5, %5 : bool3",
        ),
        (
            "%30 = refract %2, %2, %0 : float3",
            "%30 = refract %8, %8, %6 : int3",
        ),
        (
            "%30 = matmul %13, %13 : int3x3",
            "%30 = matmul %14, %14 : bool3x3",
        ),
        (
            "%30 = transpose %12 : float3x3",
            "%30 = transpose %0 : float",
        ),
        (
            "%30 = determinant %12 : float",
            "%30 = determinant %13 : int",
        ),
        ("%30 = inverse %12 : float3x3", "%30 = inverse %13 : int3x3"),
        ("%30 = countbits %10 : uint2", "%30 = countbits %27 : uint2"),
        (
            "%30, %31 = mul_wide %9, %9 : uint, uint",
            "%30, %31 = mul_wide %0, %0 : float, float",
        ),
        (
            "%30 = pack.unorm4x8 %3 : uint",
            "%30 = pack.unorm4x8 %1 : uint",
        ),
        (
            "%30 = pack.half2x16 %1 : uint",
            "%30 = pack.half2x16 %7 : uint",
        ),
        (
            "%30 = unpack.uint4x8 %9 : uint4",
            "%30 = unpack.uint4x8 %10 : uint4",
        ),
    ] {
        instruction(good, bad);
    }
}

#[test]
fn textures_are_asked_for_places_that_they_have() {
    for (good, bad) in [
        // The numbers that say how a texel is chosen.
        (
            "%30 = tex_sample.level %18, %19, %1, %0 : float4",
            "%30 = tex_sample.level %18, %19, %1, %1 : float4",
        ),
        (
            "%30 = tex_sample.compare %18, %19, %1, %0 : float",
            "%30 = tex_sample.compare %18, %19, %1, %9 : float",
        ),
        (
            "%30 = tex_sample.grad %18, %19, %1, %1, %1 : float4",
            "%30 = tex_sample.grad %18, %19, %1, %1, %2 : float4",
        ),
        // The layer does not change along the screen.
        (
            "%30 = tex_sample.grad %29, %19, %2, %1, %1 : float4",
            "%30 = tex_sample.grad %29, %19, %2, %2, %2 : float4",
        ),
        (
            "%30 = tex_sample.offset %18, %19, %1, %7 : float4",
            "%30 = tex_sample.offset %18, %19, %1, %8 : float4",
        ),
        (
            "%30 = tex_sample.offset %20, %19, %2, %7 : float4",
            "%30 = tex_sample.offset %20, %19, %2, %1 : float4",
        ),
        (
            "%30, %31 = tex_sample.status %18, %19, %1 : float4, uint",
            "%30, %31 = tex_sample.status %18, %19, %1 : float4, float",
        ),
        (
            "%30 = tex_gather.red %18, %19, %1 : float4",
            "%30 = tex_gather.red %18, %1, %1 : float4",
        ),
        (
            "tex_feedback %28, %18, %19, %1",
            "tex_feedback %28, %18, %19, %2",
        ),
        (
            "%30, %31, %32, %33, %34, %35 = tex_footprint %18, %19, %1, %9, %4 : bool, uint2, uint2, uint2, uint, uint",
            "%30, %31, %32, %33, %34, %35 = tex_footprint %18, %1, %1, %9, %4 : bool, uint2, uint2, uint2, uint, uint",
        ),
        // The place of a texel.
        (
            "%30 = tex_load %18, %7, %6 : float4",
            "%30 = tex_load %18, %7, %0 : float4",
        ),
        (
            "%30 = tex_load.offset %18, %7, %6, %7 : float4",
            "%30 = tex_load.offset %18, %7, %6, %6 : float4",
        ),
        ("tex_store %21, %10, %9", "tex_store %21, %1, %9"),
        (
            "%30 = tex_atomic.add.device %21, %10, %9 : uint",
            "%30 = tex_atomic.add.device %21, %9, %9 : uint",
        ),
        // Questions about a texture.
        (
            "%30 = tex_size %18, %6 : uint2",
            "%30 = tex_size %18, %0 : uint2",
        ),
        ("%30 = tex_levels %18 : uint", "%30 = tex_levels %19 : uint"),
        (
            "%30 = tex_sample_position %22, %6 : float2",
            "%30 = tex_sample_position %22, %0 : float2",
        ),
        (
            "%30 = tex_lod %18, %19, %1 : float",
            "%30 = tex_lod %18, %1, %1 : float",
        ),
        (
            "%30 = tex_lod %18, %19, %1 : float",
            "%30 = tex_lod %18, %19, %1 : uint",
        ),
        (
            "%30 = tex_lod %29, %19, %2 : float",
            "%30 = tex_lod %29, %19, %0 : float",
        ),
    ] {
        instruction(good, bad);
    }
}

#[test]
fn memory_holds_values_and_no_variables() {
    for (good, bad) in [
        (
            "%30, %31 = buf_load_status %23, %9 : float, uint",
            "%30, %31 = buf_load_status %23, %0 : float, uint",
        ),
        ("buf_append %25, %9", "%30 = buf_append %25, %9 : uint"),
        (
            "%30 = byte_ptr %24, %9 : ptr<storage, uint>",
            "%30 = byte_ptr %24, %9 : ptr<storage, $Pair>",
        ),
        (
            "%30 = byte_load %24, %9 : ptr<device, uint>",
            "%30 = byte_load %24, %9 : ptr<local, uint>",
        ),
        ("byte_store %24, %9, %16", "byte_store %24, %9, %17"),
        (
            "%30 = ptr_cast %17 : ptr<device, uint>",
            "%30 = ptr_cast @flat : ptr<device, uint>",
        ),
        (
            "%30 = uniform_load @sum : uint",
            "%30 = uniform_load %17 : uint",
        ),
        (
            "%30 = make %1, %0, %0 : float4",
            "%30 = make %1, undef<coopvec<float, 4>>, %0 : float4",
        ),
    ] {
        instruction(good, bad);
    }
}

#[test]
fn a_part_is_stored_into_a_vector() {
    let text = |ty: &str| {
        format!(
            "fn f(%0/to: ptr<local, {ty}>, %1/v: float2) -> void {{ store_swizzle.xy %0, %1 return }}"
        )
    };
    let problem = "function f: wrong operands: store_swizzle ";
    differ(&text("float3"), &text("float3x3"), problem);
}

#[test]
fn threads_and_the_hardware_give_what_they_know() {
    for (good, bad) in [
        (
            "%30 = system_value.wave_count : uint",
            "%30 = system_value.wave_count : ptr<shared, uint>",
        ),
        (
            "%30 = system_value.wave_count : uint",
            "%30 = system_value.wave_count %9 : uint",
        ),
        ("%30 = wave.sum %0 : float", "%30 = wave.sum %0 : float3"),
        ("%30 = wave.sum %0 : float", "%30 = wave.sum %4 : bool"),
        ("%30 = wave.xor %9 : uint", "%30 = wave.xor %0 : float"),
        (
            "%30 = wave.ballot %4 : uint4",
            "%30 = wave.ballot %4 : float4",
        ),
        (
            "%30 = wave.lane_index : uint",
            "%30 = wave.lane_index : float",
        ),
        (
            "%30 = report_hit %0, %9, %0 : bool",
            "%30 = report_hit %0, %9, undef<void> : bool",
        ),
        (
            "%30 = hit_object_get.root_constant %26, %9 : uint",
            "%30 = hit_object_get.root_constant %26, %0 : uint",
        ),
    ] {
        instruction(good, bad);
    }
}

#[test]
fn code_of_a_target_gets_the_operands_that_it_names() {
    for (good, bad) in [
        ("printf \"%d\", %16", "printf \"%d\", %17"),
        ("abort \"%d\", %16", "abort \"%d\", %17"),
        (
            "%30 = asm \"result = OpFAdd $$1 $0 $0\" %0, undef<float> : float",
            "%30 = asm \"result = OpFAdd $$1 $0 $2\" %0, undef<float> : float",
        ),
        (
            "%30 = asm \"%a = OpFAdd $$1 $0 $0; result = OpFAdd $$1 %a %a\" %0, undef<float> : float",
            "%30 = asm \"%a = OpFAdd $$1 $0 $0; result = OpFAdd $$1 %a %c\" %0, undef<float> : float",
        ),
        (
            "asm \"%a = OpFAdd $$1 $0 $0\" %0, undef<float>",
            "%30 = asm \"%a = OpFAdd $$1 $0 $0\" %0, undef<float> : float",
        ),
        // A result that nothing uses needs no name, but what gives none cannot have one.
        (
            "asm \"OpFAdd $$1 $0 $0\" %0, undef<float>",
            "asm \"%a = OpNop\" %0, undef<float>",
        ),
        (
            "asm \"OpFAdd $$1 $0 $0\" %0, undef<float>",
            "asm \"OpFAdd $$1 $0\" %0, undef<float>",
        ),
        (
            "%30 = asm \"result = OpExtInst $$1 glsl450 31 $0\" %0, undef<float> : float",
            "%30 = asm \"result = OpExtInst $$1 glsl450 31\" %0, undef<float> : float",
        ),
        // The set of the line before knows no instruction with the other number.
        (
            "%30 = asm \"%s = OpExtInstImport 'GLSL.std.450'; result = OpExtInst $$1 %s 31 $0\" %0, undef<float> : float",
            "%30 = asm \"%s = OpExtInstImport 'GLSL.std.450'; result = OpExtInst $$1 %s 3100 $0\" %0, undef<float> : float",
        ),
        (
            "%30 = asm \"result = truncate $$1 $$1 $0\" %0, undef<float> : float",
            "%30 = asm \"result = truncate $$1 $$1\" %0, undef<float> : float",
        ),
        (
            "asm \"OpFAdd $$1 $0 $0\" %0, undef<float>",
            "asm \"OpFAdd $$1 $0 $0 $0\" %0, undef<float>",
        ),
        (
            "asm \"OpFAdd $$1 $0 $0\" %0, undef<float>",
            "asm \"OpFAdd $$1 $0 'text'\" %0, undef<float>",
        ),
        (
            "asm \"OpFAdd $$1 $0 $0\" %0, undef<float>",
            "asm \"OpFAdd $0 $0 $0\" %0, undef<float>",
        ),
        ("asm \"OpCapability 22\"", "asm \"OpCapability 9999\""),
        (
            "asm \"%n = OpSpecConstantOp $$0 128 $0 $0\" uint(1)",
            "asm \"%n = OpSpecConstantOp $$0 0\" uint(1)",
        ),
        // Behind a number of the program, the emitter counts what follows.
        (
            "asm \"%t = OpTypeImage $$0 !1\" undef<float>, uint(1)",
            "asm \"%t = OpTypeImage $$0 1\" undef<float>, uint(1)",
        ),
        // Code cannot leave a block by itself.
        ("asm \"OpNop\"", "asm \"OpReturn\""),
        // The value of the argument decides whether another number has to follow.
        (
            "asm \"OpStore &0 $1 !2\" %17, %9, uint(2)",
            "asm \"OpStore &0 $1 2\" %17, %9, uint(2)",
        ),
        (
            "%30 = native_read \"+ mark\\nMARK\" : int",
            "%30 = native_read \"+ mark\\nMARK\" %6 : int",
        ),
    ] {
        instruction(good, bad);
    }
}

#[test]
fn a_loop_is_the_only_thing_that_goes_on() {
    differ(
        "fn f() -> void { loop^0 () { continue^0 } step () { next^0 } unreachable }",
        "fn f() -> void { block^0 { continue^0 } unreachable }",
        "wrong operands: continue",
    );
    differ(
        "fn f() -> void { loop^0 () { continue^0 } step () { next^0 } unreachable }",
        "fn f() -> void { loop^0 () { next^0 } step () { next^0 } unreachable }",
        "wrong operands: next",
    );
}

#[test]
fn a_constant_has_the_parts_of_its_type() {
    let holding = |ty: &str, parts: &str| {
        format!(
            "struct Pair {{ a: float, b: int }}\nstatic @x: {ty} in private = const<{ty}>{{{parts}}}"
        )
    };
    let problem = "a constant: it has other parts than its type";
    for (ty, good, bad) in [
        ("float2", "float(1), float(2)", "float(1), int(2)"),
        ("float2", "float(1), float(2)", "float(1)"),
        ("int[2]", "int(1), int(2)", "int(1), int(2), int(3)"),
        ("$Pair", "float(1), int(2)", "int(2), float(1)"),
        ("$Pair", "float(1), int(2)", "float(1)"),
        (
            "float2x2",
            "const<float2>{float(1), float(2)}, const<float2>{float(3), float(4)}",
            "float(1), float(2), float(3), float(4)",
        ),
    ] {
        differ(&holding(ty, good), &holding(ty, bad), problem);
    }
}

#[test]
fn a_type_is_made_of_values() {
    for (good, bad, problem) in [
        (
            "param @x: tex<2d, float4> in handle",
            "param @x: tex<2d, float3x3> in handle",
            "the elements of a texture are neither numbers nor vectors",
        ),
        (
            "fn f(%0: ptr<device, void>) -> void { return }",
            "fn f(%0: ptr<local, void>) -> void { return }",
            "a variable has no type",
        ),
        (
            "static @x: ptr<device, uint>[2] in private",
            "static @x: ptr<local, uint>[2] in private",
            "the elements are no values",
        ),
        (
            "static @x: uint[2] in private",
            "static @x: void[2] in private",
            "the elements are no values",
        ),
        (
            "fn f(%0: ptr<local, ptr<device, uint>>) -> void { return }",
            "fn f(%0: ptr<local, ptr<local, uint>>) -> void { return }",
            "a variable holds the address of another one",
        ),
        (
            "struct A { x: uint }",
            "struct A { x: void }",
            "struct A: a field is no value",
        ),
        (
            "struct A { x: ptr<device, uint> }",
            "struct A { x: ptr<local, uint> }",
            "struct A: a field is no value",
        ),
    ] {
        differ(good, bad, problem);
    }
}

/// A vertex shader that takes or gives something.
fn vertex(structs: &str, takes: &str, gives: &str) -> String {
    format!("{structs} fn f(%0: {takes}) -> {gives} {{ unreachable }} entry vertex \"f\" f")
}

#[test]
fn stages_exchange_numbers_that_can_be_counted() {
    let end = "the locations of a value that stages exchange do not end";
    let field = |f: &str| format!("struct V {{ m: {f} }}");
    let inside = |f: &str| format!("struct V {{ m: {f} }} struct W {{ v: $V[2] }}");
    for (good, bad) in [
        (
            vertex(&field("float2x2 io(COLOR 0 loc 4294967294)"), "$V", "void"),
            vertex(&field("float2x2 io(COLOR 0 loc 4294967295)"), "$V", "void"),
        ),
        (
            vertex(
                &inside("float[3] io(COLOR 0 loc 4294967293)"),
                "float",
                "$W",
            ),
            vertex(
                &inside("float[3] io(COLOR 0 loc 4294967294)"),
                "float",
                "$W",
            ),
        ),
        (
            vertex("", "float io(COLOR 0 loc 4294967295)", "void"),
            vertex("", "float[2] io(COLOR 0 loc 4294967295)", "void"),
        ),
        (
            vertex("", "float", "float4 sys(SV_Target 0 loc 4294967295)"),
            vertex("", "float", "float2x2 sys(SV_Target 0 loc 4294967295)"),
        ),
    ] {
        differ(&good, &bad, end);
    }
    differ(
        "fn f(%0: float2[3] patch received) -> void { return }",
        "fn f(%0: float2[0] patch received) -> void { return }",
        "a parameter for a patch is not an array of points",
    );
}

/// Structs of which the last one has a factor of this type.
fn factors(ty: &str) -> String {
    format!(
        "struct A {{ x: float }} struct M {{ m: float2x2 }} struct F {{ e: {ty} sys(SV_TessFactor 0) }}"
    )
}

/// A domain shader that takes this.
fn domain(structs: &str, takes: &str) -> String {
    let setup = "setup(domain tri, partitioning integer)";
    format!("{structs} fn f(%0: {takes}) -> void {{ return }} entry domain \"f\" f {setup}")
}

/// A hull shader whose function for a patch takes and gives this.
fn hull(structs: &str, takes: &str, gives: &str) -> String {
    let setup = "setup(gives triangle_cw, domain tri, partitioning integer, vertices 3, patch p)";
    format!(
        "{structs} fn p(%0: {takes}) -> {gives} {{ unreachable }} fn h() -> void {{ return }} entry hull \"h\" h {setup}"
    )
}

#[test]
fn factors_of_tessellation_are_numbers() {
    let list = "factors are something else than numbers or an array of them";
    let deep = |ty: &str| factors(ty) + " struct G { f: $F }";
    let taken = |ty: &str| domain(&factors(ty), "$F");
    let given = |ty: &str| hull(&factors(ty), "float", "$F");
    let written = |ty: &str| hull(&factors(ty), "out ptr<local, $F>", "void");
    for bad in ["float2x3", "float2x3[2]", "$A[2]", "$M"] {
        differ(&taken("float[3]"), &taken(bad), list);
        differ(&given("float3"), &given(bad), list);
        differ(
            &domain(&deep("float[2][2]"), "$G"),
            &domain(&deep(bad), "$G"),
            list,
        );
        let alone = |ty: &str| {
            domain(
                &factors("float"),
                &format!("{ty} sys(SV_InsideTessFactor 0)"),
            )
        };
        differ(&alone("float"), &alone(bad), list);
    }
    for bad in ["float2x3[2]", "$A[2]"] {
        differ(&written("float"), &written(bad), list);
        differ(
            &domain(&factors("float"), "$F[2]"),
            &domain(&factors(bad), "$F[2]"),
            list,
        );
    }
}

/// The source has programs with all of these.
/// Some of them are right, and the passes say what is wrong with the others.
#[test]
fn what_no_stage_takes_as_factors_can_have_any_type() {
    for ty in ["float2x3", "float2x3[2]", "$A[2]"] {
        let all = factors(ty);
        for text in [
            // Data of a program, and a function that no stage calls.
            format!("{all} static @x: $F in private"),
            format!("{all} fn f(%0: {ty} sys(SV_TessFactor 0)) -> $F {{ unreachable }}"),
            vertex(&all, "$F", "$F"),
            hull(&all, "$F", "void"),
            hull(&all, "inout ptr<local, $F>", "void"),
            domain(&all, "$F[3] patch made"),
            // The semantic around it is the one that counts.
            domain(&format!("{all} struct N {{ f: $F io(UV 0) }}"), "$N"),
        ] {
            assert_eq!(problems_of(&text), "", "{text}");
        }
    }
    // Some targets take the rows of a matrix for the factors.
    let one = factors("float2x3");
    for text in [
        hull(&one, "out ptr<local, $F>", "void"),
        domain(&one, "$F[2]"),
    ] {
        assert_eq!(problems_of(&text), "", "{text}");
    }
}

/// All vertices of a mesh or of a patch have the same number, however many there are.
#[test]
fn the_last_number_is_there_for_each_vertex() {
    let global = "output @color: float3[64] in output io(COLOR 0 loc 4294967295)";
    assert_eq!(problems_of(global), "");
}

/// A struct can have more parts than there is time to count, when each holds the one before many times.
#[test]
fn counting_the_numbers_of_a_value_ends() {
    let mut text = String::from("struct S0 { x: float }\n");
    for i in 1..60 {
        let last = i - 1;
        text += &format!("struct S{i} {{ x: $S{last}, y: $S{last} }}\n");
    }
    let one = "struct V { x: $S59 io(COLOR 0 loc 4294967295) }";
    let said = problems_of(&vertex(&format!("{text}{one}"), "$V", "void"));
    assert!(said.contains("do not end"), "{said}");
    // Without a semantic around them, each of the parts can have one.
    assert_eq!(problems_of(&vertex(&text, "$S59", "void")), "");
}
