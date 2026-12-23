//! Resources are named where they are used.

mod common;

use common::*;
use slag_base::{Diags, Names};
use slag_ir::*;
use slag_passes::*;

fn separated(lang: Lang, m: &Module<Mono>, names: &mut Names) -> Result<Module<Mono>, String> {
    let mut m = m.clone();
    let mut diags = Diags::new();
    let platform = Platform::new(lang);
    let layouts = slag_layout::assign(&mut m, &platform, names, &mut diags);
    let order = calls::callees_first(&m, names, &mut diags).unwrap();
    calls::copy_arguments(&mut m);
    calls::inline(&mut m, &order, &mut diags, resources::needs_inlining).unwrap();
    let (mut t, funcs) = split(&mut m);
    for (_, f) in funcs.iter_mut() {
        clean(&mut f.body, &mut t);
    }
    let done = resources::split_resources(&mut m, &platform, names, &mut diags, &layouts);
    if done.is_none() {
        return Err(diags
            .iter()
            .filter(|d| d.severity == slag_base::Severity::Error)
            .map(|d| format!("{}: {}\n", d.code, d.message))
            .collect());
    }
    let (mut t, funcs) = split(&mut m);
    for (_, f) in funcs.iter_mut() {
        clean(&mut f.body, &mut t);
    }
    let order = calls::callees_first(&m, names, &mut diags).unwrap();
    let m: Module<Mono> = compact::compact(&m, &order);
    let problems = verify(&m, names);
    assert!(problems.is_empty(), "{problems:#?}\n{}", print(&m, names));
    assert_named(&m, names);
    Ok(m)
}

/// Every resource comes from a global, or from an element of one.
fn assert_named(m: &Module<Mono>, names: &Names) {
    for (_, f) in m.funcs.iter() {
        let b = &f.body;
        let defs = b.definitions();
        let holds = |t: TypeId| match m.ty(t) {
            Type::Ptr { to, .. } => m.has_resource(to),
            _ => m.has_resource(t),
        };
        for (v, &ty) in b.values.iter() {
            if !holds(ty) {
                continue;
            }
            let op = defs[v].map(|i| b.insts[i].op);
            assert!(
                matches!(op, Some(Op::Load | Op::ElemPtr)),
                "{v:?} is a resource from {op:?}\n{}",
                print(m, names)
            );
        }
    }
    for (_, s) in m.structs.iter() {
        assert!(s.fields.iter().all(|f| !m.has_resource(f.ty)));
    }
}

fn check(lang: Lang, text: &str, expected: &str) {
    let (m, mut names) = read(text);
    let m = separated(lang, &m, &mut names).unwrap();
    expect(&print(&m, &names), expected);
}

fn refused(lang: Lang, text: &str) -> String {
    let (m, mut names) = read(text);
    separated(lang, &m, &mut names).unwrap_err()
}

#[test]
fn random_programs_with_resources_compute_the_same() {
    let o = random::Options {
        resources: true,
        ..Default::default()
    };
    check_sizes(o, |m, names| separated(Lang::Spirv, m, names).ok());
}

#[test]
fn random_programs_without_resources_compute_the_same() {
    check_sizes(random::Options::default(), |m, names| {
        Some(separated(Lang::Spirv, m, names).unwrap())
    });
}

const MATERIALS: &str = r#"
struct Material { color: float4, base: tex<2d, float4>, s: sampler, rough: float }
struct Scene { ambient: float3, mats: $Material[8] }
param @scene: $Scene in handle
param @one: cbuffer<$Material, target> in handle
param @scale: float in uniform
fn shade(%0/m: $Material, %1/uv: float2) -> float4 {
  %2 = field.1 %0 : tex<2d, float4>
  %3 = field.2 %0 : sampler
  %4 = tex_sample.zero %2, %3, %1 : float4
  %5 = field.0 %0 : float4
  %6 = mul %4, %5 : float4
  return %6
}
fn main(%0/i: uint, %1/uv: float2) -> float4 {
  %2 = field_ptr.1 @scene : ptr<handle, $Material[8]>
  %3 = elem_ptr %2, %0 : ptr<handle, $Material>
  %4 = load %3 : $Material
  %5 = call shade(%4, %1) : float4
  %6 = load @one : cbuffer<$Material, target>
  %7 = const_ptr %6 : ptr<uniform, $Material>
  %8 = load %7 : $Material
  %9 = call shade(%8, %1) : float4
  %10 = load @scale : float
  %11 = splat %10 : float4
  %12 = mul %9, %11 : float4
  %13 = add %5, %12 : float4
  return %13
}
"#;

#[test]
fn structs_with_resources_are_separated() {
    check(
        Lang::Spirv,
        MATERIALS,
        r#"
        struct Material { color: float4, rough: float }
        struct GlobalParams { scene: $Scene, scale: float }
        struct Scene { ambient: float3, mats: $Material[8] }
        param @scene.mats.base: tex<2d, float4>[8] in handle bind(descriptor 0 1)
        param @scene.mats.s: sampler[8] in handle bind(descriptor 0 2)
        param @one: cbuffer<$Material, target> in handle bind(descriptor 0 3)
        param @one.base: tex<2d, float4> in handle bind(descriptor 0 4)
        param @one.s: sampler in handle bind(descriptor 0 5)
        param @globalParams: cbuffer<$GlobalParams, target> in handle bind(descriptor 0 0)
        fn shade#0(%0: uint, %1/uv: float2) -> float4 {
          %2 = elem_ptr @scene.mats.base, %0 : ptr<handle, tex<2d, float4>>
          %3 = load %2 : tex<2d, float4>
          %4 = elem_ptr @scene.mats.s, %0 : ptr<handle, sampler>
          %5 = load %4 : sampler
          %6 = tex_sample.zero %3, %5, %1 : float4
          %7 = load @globalParams : cbuffer<$GlobalParams, target>
          %8 = const_ptr %7 : ptr<uniform, $GlobalParams>
          %9 = field_ptr.0 %8 : ptr<uniform, $Scene>
          %10 = field_ptr.1 %9 : ptr<uniform, $Material[8]>
          %11 = elem_ptr %10, %0 : ptr<uniform, $Material>
          %12 = field_ptr.0 %11 : ptr<uniform, float4>
          %13 = load %12 : float4
          %14 = mul %6, %13 : float4
          return %14
        }
        fn shade#1(%0/uv: float2) -> float4 {
          %1 = load @one.base : tex<2d, float4>
          %2 = load @one.s : sampler
          %3 = tex_sample.zero %1, %2, %0 : float4
          %4 = load @one : cbuffer<$Material, target>
          %5 = const_ptr %4 : ptr<uniform, $Material>
          %6 = field_ptr.0 %5 : ptr<uniform, float4>
          %7 = load %6 : float4
          %8 = mul %3, %7 : float4
          return %8
        }
        fn main(%0/i: uint, %1/uv: float2) -> float4 {
          %2 = call shade#0(%0, %1) : float4
          %3 = call shade#1(%1) : float4
          %4 = load @globalParams : cbuffer<$GlobalParams, target>
          %5 = const_ptr %4 : ptr<uniform, $GlobalParams>
          %6 = field_ptr.1 %5 : ptr<uniform, float>
          %7 = load %6 : float
          %8 = splat %7 : float4
          %9 = mul %3, %8 : float4
          %10 = add %2, %9 : float4
          return %10
        }
        "#,
    );
}

#[test]
fn bindings_are_those_of_the_target() {
    let (m, mut names) = read(MATERIALS);
    let mut found = String::new();
    for lang in [Lang::Hlsl, Lang::Metal, Lang::Wgsl] {
        let m = separated(lang, &m, &mut names).unwrap();
        for (_, g) in m.globals.iter() {
            let b = g.bindings.iter().map(|b| (b.class.name(), b.set, b.index));
            let b: Vec<_> = b.collect();
            found += &format!("{lang:?} {} {b:?}\n", names.get(g.name));
        }
    }
    expect(
        &found,
        r#"
        Hlsl scene.mats.base [("t", 0, 0)]
        Hlsl scene.mats.s [("s", 0, 0)]
        Hlsl one [("b", 0, 1)]
        Hlsl one.base [("t", 0, 8)]
        Hlsl one.s [("s", 0, 8)]
        Hlsl globalParams [("b", 0, 0)]
        Metal scene.mats.base [("texture", 0, 0)]
        Metal scene.mats.s [("sampler", 0, 0)]
        Metal one [("buffer", 0, 1)]
        Metal one.base [("texture", 0, 8)]
        Metal one.s [("sampler", 0, 8)]
        Metal globalParams [("buffer", 0, 0)]
        Wgsl scene.mats.base [("descriptor", 0, 1)]
        Wgsl scene.mats.s [("descriptor", 0, 2)]
        Wgsl one [("descriptor", 0, 3)]
        Wgsl one.base [("descriptor", 0, 4)]
        Wgsl one.s [("descriptor", 0, 5)]
        Wgsl globalParams [("descriptor", 0, 0)]
        "#,
    );
}

#[test]
fn a_choice_between_elements_of_one_array_is_an_index() {
    check(
        Lang::Spirv,
        r#"
param @buffers: bytes<ro>[4] in handle
fn main(%0/c: bool, %1/i: uint) -> uint {
  %2 = load @buffers : bytes<ro>[4]
  %3 = if^1 %0 : bytes<ro> {
    %4 = elem %2, %1 : bytes<ro>
    break^1 %4
  } else {
    %5 = elem %2, uint(3) : bytes<ro>
    break^1 %5
  }
  %6 = byte_load %3, uint(0) : uint
  return %6
}
"#,
        r#"
        param @buffers: bytes<ro>[4] in handle bind(descriptor 0 0)
        fn main(%0/c: bool, %1/i: uint) -> uint {
          %2 = select %0, %1, uint(3) : uint
          %3 = elem_ptr @buffers, %2 : ptr<handle, bytes<ro>>
          %4 = load %3 : bytes<ro>
          %5 = byte_load %4, uint(0) : uint
          return %5
        }
        "#,
    );
}

#[test]
fn a_choice_between_parameters_is_refused() {
    let text = r#"
param @a: bytes<ro> in handle
param @b: bytes<ro> in handle
fn main(%0/c: bool) -> uint {
  %1 = load @a : bytes<ro>
  %2 = load @b : bytes<ro>
  %3 = select %0, %1, %2 : bytes<ro>
  %4 = byte_load %3, uint(0) : uint
  return %4
}
"#;
    let why = "which resource this is depends on values that are known only when the shader runs";
    assert_eq!(refused(Lang::Spirv, text), format!("E56004: {why}\n"));
    assert_eq!(refused(Lang::Metal, text), format!("E56019: {why}\n"));
}

#[test]
fn a_resource_that_was_never_set_is_refused() {
    let text = r#"
fn main() -> uint {
  %0 = var : ptr<local, bytes<ro>>
  %1 = load %0 : bytes<ro>
  %2 = byte_load %1, uint(0) : uint
  return %2
}
"#;
    assert_eq!(
        refused(Lang::Spirv, text),
        "E56003: a resource is used here that has never been set\n"
    );
}

#[test]
fn a_buffer_of_resources_is_refused() {
    let text = r#"
struct S { n: uint, b: bytes<ro> }
param @list: structured<$S, ro> in handle
fn main() -> uint {
  %0 = load @list : structured<$S, ro>
  %1 = buf_ptr %0, uint(0) : ptr<storage, $S>
  %2 = field_ptr.0 %1 : ptr<storage, uint>
  %3 = load %2 : uint
  return %3
}
"#;
    assert_eq!(
        refused(Lang::Spirv, text),
        "E38204: the elements of the structured buffer `list` contain a resource\n"
    );
}

/// The way to a handle in an argument buffer has one byte offset for each pointer in it.
#[test]
fn a_block_that_metal_cannot_reach_is_refused() {
    let refused = |param: &str, way: &str| {
        let text = format!(
            r#"
struct In {{ b: bytes<ro> }}
struct Out {{ c: cbuffer<$In> }}
param @p: {param} in handle
fn main(%0/i: uint) -> uint {{
{way}
  %8 = byte_load %7, %0 : uint
  return %8
}}
"#
        );
        refused(Lang::Metal, &text)
    };
    assert_eq!(
        refused(
            "block<$In>[2]",
            "  %1 = elem_ptr @p, %0 : ptr<handle, block<$In>>
  %2 = load %1 : block<$In>
  %3 = const_ptr %2 : ptr<uniform, $In>
  %4 = field_ptr.0 %3 : ptr<uniform, bytes<ro>>
  %7 = load %4 : bytes<ro>",
        ),
        "S0001: slag does not support an array of parameter blocks that contain resources, on Metal yet\n"
    );
    assert_eq!(
        refused(
            "block<$Out>",
            "  %1 = load @p : block<$Out>
  %2 = const_ptr %1 : ptr<uniform, $Out>
  %3 = field_ptr.0 %2 : ptr<uniform, cbuffer<$In>>
  %4 = load %3 : cbuffer<$In>
  %5 = const_ptr %4 : ptr<uniform, $In>
  %6 = field_ptr.0 %5 : ptr<uniform, bytes<ro>>
  %7 = load %6 : bytes<ro>",
        ),
        "S0001: slag does not support a constant buffer that contains resources, in a parameter block on Metal yet\n"
    );
    assert_eq!(
        refused(
            "block<cbuffer<$In>>",
            "  %1 = load @p : block<cbuffer<$In>>
  %2 = const_ptr %1 : ptr<uniform, cbuffer<$In>>
  %3 = load %2 : cbuffer<$In>
  %4 = const_ptr %3 : ptr<uniform, $In>
  %5 = field_ptr.0 %4 : ptr<uniform, bytes<ro>>
  %7 = load %5 : bytes<ro>",
        ),
        "S0001: slag does not support a constant buffer whose content is itself a resource yet\n"
    );
}

/// A module may declare parameters for other entry points.
#[test]
fn a_parameter_that_is_not_used_is_not_refused() {
    check(
        Lang::Metal,
        r#"
struct In { b: bytes<ro> }
param @p: block<$In>[2] in handle
param @one: bytes<ro> in handle
fn main() -> uint {
  %0 = load @one : bytes<ro>
  %1 = byte_load %0, uint(0) : uint
  return %1
}
"#,
        r#"
        param @one: bytes<ro> in handle bind(buffer 0 2)
        fn main() -> uint {
          %0 = load @one : bytes<ro>
          %1 = byte_load %0, uint(0) : uint
          return %1
        }
        "#,
    );
}

/// A constant has no resources, but the data next to them has values.
#[test]
fn the_data_in_a_constant_with_resources_is_kept() {
    check(
        Lang::Spirv,
        r#"
struct Maybe { map: tex<2d, float4>, some: bool, more: float[2] }
param @map: tex<2d, float4> in handle
fn choose(%0: $Maybe, %1: uint) -> float {
  %2 = field.1 %0 : bool
  %3 = field.2 %0 : float[2]
  %4 = elem %3, %1 : float
  %5 = select %2, %4, float(5.0) : float
  return %5
}
fn main(%0: uint) -> float {
  %1 = call choose(zero<$Maybe>, %0) : float
  %2 = load @map : tex<2d, float4>
  %3 = with_field.0 const<$Maybe>{zero<tex<2d, float4>>, true, const<float[2]>{float(1.0), float(2.0)}}, %2 : $Maybe
  %4 = call choose(%3, %0) : float
  %5 = add %1, %4 : float
  return %5
}
"#,
        r#"
        fn choose#0(%0: bool, %1: float[2], %2: uint) -> float {
          %3 = elem %1, %2 : float
          %4 = select %0, %3, float(5.0) : float
          return %4
        }
        fn choose#1(%0: bool, %1: float[2], %2: uint) -> float {
          %3 = elem %1, %2 : float
          %4 = select %0, %3, float(5.0) : float
          return %4
        }
        fn main(%0: uint) -> float {
          %1 = call choose#0(false, zero<float[2]>, %0) : float
          %2 = call choose#1(true, const<float[2]>{float(1.0), float(2.0)}, %0) : float
          %3 = add %1, %2 : float
          return %3
        }
        "#,
    );
}

/// Nobody goes over so many elements, but the data in them must not get lost without a word.
#[test]
fn a_long_constant_with_resources_is_refused() {
    let why = refused(
        Lang::Spirv,
        r#"
struct Maybe { map: tex<2d, float4>, some: bool }
fn main(%0: uint) -> bool {
  %1 = elem zero<$Maybe[20000]>, %0 : $Maybe
  %2 = field.1 %1 : bool
  return %2
}
"#,
    );
    assert!(why.starts_with("E56004: "), "{why}");
}
