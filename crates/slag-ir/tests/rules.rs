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
