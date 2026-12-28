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
    wrapped::wrap(&mut m, lang);
    let layouts = slag_layout::assign(&mut m, &platform, names, &mut diags);
    let order = calls::callees_first(&m, names, &mut diags).unwrap();
    if !lang.is_khronos() {
        pairs::separate(&mut m, lang, names);
    }
    calls::copy_arguments(&mut m);
    let has_made = asm::makes_resources(&m, &order);
    calls::inline(
        &mut m,
        &order,
        &mut Room::unlimited(),
        &mut diags,
        |m, f| resources::needs_inlining(m, f, has_made),
    )
    .unwrap();
    let set = layouts.bindless_set;
    if descriptors::declare_heaps(&mut m, &order, &platform, set, names, &mut diags).is_none() {
        return Err(errors(&diags));
    }
    let (mut t, funcs) = split(&mut m);
    for (_, f) in funcs.iter_mut() {
        clean(&mut f.body, &mut t);
    }
    let done = resources::split_resources(
        &mut m,
        &platform,
        &mut Room::unlimited(),
        names,
        &mut diags,
        &layouts,
    );
    if done.is_none() {
        return Err(errors(&diags));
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

const LANGS: [Lang; 6] = [
    Lang::Spirv,
    Lang::Glsl,
    Lang::Hlsl,
    Lang::Metal,
    Lang::Wgsl,
    Lang::Dxil,
];

fn errors(diags: &Diags) -> String {
    diags
        .iter()
        .filter(|d| d.severity == slag_base::Severity::Error)
        .map(|d| format!("{}: {}\n", d.code, d.message))
        .collect()
}

/// Every resource comes from a global, or from an element of one. Only code for the target makes others, which parameters may pass on.
fn assert_named(m: &Module<Mono>, names: &Names) {
    let all = m.funcs.iter().flat_map(|(_, f)| f.body.insts.iter());
    let has_block = all.into_iter().any(|(_, i)| i.op.is_foreign());
    for (_, f) in m.funcs.iter() {
        let b = &f.body;
        let defs = b.definitions();
        let holds = |t: TypeId| match m.ty(t) {
            // A query is a variable by itself.
            Type::Ptr { to, .. } => {
                m.has_resource(to) && !matches!(m.ty(to), Type::RayQuery { .. })
            }
            _ => m.has_resource(t),
        };
        for (v, &ty) in b.values.iter() {
            if !holds(ty) {
                continue;
            }
            let op = defs[v].map(|i| b.insts[i].op);
            assert!(
                matches!(op, Some(Op::Load | Op::ElemPtr | Op::ResourceAt))
                    || has_block
                        && matches!(op, None | Some(Op::Asm | Op::Native | Op::NativeRead)),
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

/// A texture has no bits that a debugger could read, so a variable with one is described by the data beside it.
/// Each part is told by itself, and the numbers of the members are those that the type has now.
#[test]
fn a_debugger_learns_the_data_beside_resources() {
    check(
        Lang::Spirv,
        r#"
struct Layer { map: tex<2d, float4>, scale: float2 }
struct Material { s: sampler, color: float4, layers: $Layer[2], rough: float }
param @one: cbuffer<$Material, target> in handle
param @other: tex<2d, float4> in handle
fn main(%0/at: int2) -> float4 {
  %1 = shown "m" : $Material
  %2 = load @one : cbuffer<$Material, target>
  %3 = const_ptr %2 : ptr<uniform, $Material>
  %4 = load %3 : $Material
  tell %1, %4
  %5 = load @other : tex<2d, float4>
  tell %1, %5, uint(2), uint(1), uint(0)
  tell %1, const<float2>{float(1), float(2)}, uint(2), uint(1), uint(1)
  tell %1, float(4), uint(3)
  %6 = shown "t" : tex<2d, float4>
  tell %6, %5
  %7 = tex_load %5, %0, int(0) : float4
  return %7
}
"#,
        r#"
struct Material { color: float4, layers: $Layer[2], rough: float }
struct Layer { scale: float2 }
param @one: cbuffer<$Material, target> in handle bind(descriptor 0 0)
param @other: tex<2d, float4> in handle bind(descriptor 0 3)
fn main(%0/at: int2) -> float4 {
  %1 = shown "m" : $Material
  %2 = load @one : cbuffer<$Material, target>
  %3 = const_ptr %2 : ptr<uniform, $Material>
  %4 = field_ptr.0 %3 : ptr<uniform, float4>
  %5 = load %4 : float4
  %6 = load @one : cbuffer<$Material, target>
  %7 = const_ptr %6 : ptr<uniform, $Material>
  %8 = field_ptr.2 %7 : ptr<uniform, float>
  %9 = load %8 : float
  tell %1, %5, uint(0)
  %10 = load @one : cbuffer<$Material, target>
  %11 = const_ptr %10 : ptr<uniform, $Material>
  %12 = field_ptr.1 %11 : ptr<uniform, $Layer[2]>
  %13 = elem_ptr %12, uint(0) : ptr<uniform, $Layer>
  %14 = field_ptr.0 %13 : ptr<uniform, float2>
  %15 = load %14 : float2
  tell %1, %15, uint(1), uint(0), uint(0)
  %16 = load @one : cbuffer<$Material, target>
  %17 = const_ptr %16 : ptr<uniform, $Material>
  %18 = field_ptr.1 %17 : ptr<uniform, $Layer[2]>
  %19 = elem_ptr %18, uint(1) : ptr<uniform, $Layer>
  %20 = field_ptr.0 %19 : ptr<uniform, float2>
  %21 = load %20 : float2
  tell %1, %21, uint(1), uint(1), uint(0)
  tell %1, %9, uint(2)
  tell %1, const<float2>{float(1.0), float(2.0)}, uint(1), uint(1), uint(0)
  tell %1, float(4.0), uint(2)
  %22 = load @other : tex<2d, float4>
  %23 = tex_load %22, %0, int(0) : float4
  return %23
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
          %3 = nonuniform %2 : uint
          %4 = elem_ptr @buffers, %3 : ptr<handle, bytes<ro>>
          %5 = load %4 : bytes<ro>
          %6 = byte_load %5, uint(0) : uint
          return %6
        }
        "#,
    );
}

#[test]
fn a_choice_between_addresses_of_structures_is_an_address() {
    let text = "
fn trace(%0/scene: accel, %1/mask: uint) -> void {
  %2 = var : ptr<local, rayquery<0>>
  ray_query.trace %2, %0, uint(0), %1, zero<float3>, float(0.0), zero<float3>, float(1.0)
  return
}
fn main(%0/c: bool, %1/a: uint2, %2/b: uint2) -> void {
  %3 = resource_at %1 : accel
  %4 = if^1 %0 : accel {
    %5 = resource_at %2 : accel
    break^1 %5
  } else {
    break^1 %3
  }
  call trace(%4, uint(255))
  return
}
";
    let expected = "
fn trace(%0: uint2, %1/mask: uint) -> void {
  %2 = var : ptr<local, rayquery<0>>
  %3 = resource_at %0 : accel
  ray_query.trace %2, %3, uint(0), %1, zero<float3>, float(0.0), zero<float3>, float(1.0)
  return
}
fn main(%0/c: bool, %1/a: uint2, %2/b: uint2) -> void {
  %3 = select %0, %2, %1 : uint2
  call trace(%3, uint(255))
  return
}
";
    check(Lang::Spirv, text, expected);
}

const UNSET: &str = "E56003: a resource is used here that has never been set\n";

/// Whatever would touch such a resource goes away, also through the address of an element and in a function that gets the resource.
#[test]
fn nothing_touches_a_resource_that_was_never_set() {
    let text = "
param @a: bytes<ro> in handle
fn both(%0/x: bytes<ro>, %1/y: bytes<ro>) -> uint {
  %2 = byte_load %0, uint(0) : uint
  %3 = byte_load %1, uint(4) : uint
  %4 = add %2, %3 : uint
  return %4
}
fn main(%0/k: int) -> uint {
  %1 = var : ptr<local, bytes<ro>>
  %2 = load @a : bytes<ro>
  %3 = load %1 : bytes<ro>
  %4 = call both(%2, %3) : uint
  %5 = var : ptr<local, structured<uint, rw, target>>
  %6 = load %5 : structured<uint, rw, target>
  %7 = buf_ptr %6, %0 : ptr<storage, uint>
  store %7, %4
  %8 = atomic.add.device %7, uint(1) : uint
  %9 = load %7 : uint
  %10 = max %4, %9 : uint
  return %10
}
";
    let expected = "
param @a: bytes<ro> in handle bind(descriptor 0 0)
fn both() -> uint {
  %0 = load @a : bytes<ro>
  %1 = byte_load %0, uint(0) : uint
  %2 = add %1, undef<uint> : uint
  return %2
}
fn main(%0/k: int) -> uint {
  %1 = call both() : uint
  %2 = max %1, undef<uint> : uint
  return %2
}
";
    check(Lang::Spirv, text, expected);
}

#[test]
fn what_cannot_go_away_wants_a_resource_that_is_set() {
    let append = "
fn main() -> void {
  buf_append undef<structured<uint, append, target>>, uint(1)
  return
}
";
    let array = "
param @a: tex<2d, float4> in handle
fn main(%0/k: int, %1/at: int2) -> float4 {
  %2 = load @a : tex<2d, float4>
  %3 = make %2, undef<tex<2d, float4>> : tex<2d, float4>[2]
  %4 = elem %3, %0 : tex<2d, float4>
  %5 = tex_load %4, %1, int(0) : float4
  return %5
}
";
    for lang in LANGS {
        let is_refused = |text: &str| {
            let (m, mut names) = read(text);
            let result = separated(lang, &m, &mut names);
            result.map_err(|e| assert_eq!(e, UNSET)).is_err()
        };
        // Elsewhere a counter is a buffer of its own.
        assert_eq!(is_refused(append), !lang.is_d3d(), "{lang:?}");
        // Only SPIR-V has such arrays, and there every element has to be something.
        assert_eq!(is_refused(array), lang == Lang::Spirv, "{lang:?}");
    }
}

/// `none` is a value of zeros, and a variable without a value is undefined.
#[test]
fn an_optional_that_is_always_none_has_no_resource() {
    let text = "
fn main(%0/at: int2) -> float4 {
  %1 = tex_load zero<tex<2d, float4>>, %0, int(0) : float4
  return %1
}
";
    let none = "E56004: a resource is used here, but there is none\n";
    for lang in LANGS {
        let (m, mut names) = read(text);
        let refusal = separated(lang, &m, &mut names).err();
        let accepts = lang.is_d3d() || lang == Lang::Metal;
        assert_eq!(refusal.as_deref(), (!accepts).then_some(none), "{lang:?}");
    }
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
entry compute "main" main threads 1 1 1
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
        "E56101: 'p' has a constant buffer that contains resources, which Metal does not allow in a parameter block\n"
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
        "E56101: 'p' has a constant buffer that contains resources, which Metal does not allow in a parameter block\n"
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

const COMBINED: &str = r#"
param @c: tex<2d, float, combined>[4] in handle
param @t: tex<2d, float> in handle
param @s: sampler in handle
fn read(%0/x: tex<2d, float, combined>) -> float {
  %1 = tex_sample.level %0, zero<float2>, float(0.0) : float
  return %1
}
fn main(%0/i: uint) -> float {
  %1 = load @c : tex<2d, float, combined>[4]
  %2 = elem %1, %0 : tex<2d, float, combined>
  %3 = call read(%2) : float
  %4 = load @t : tex<2d, float>
  %5 = load @s : sampler
  %6 = tex_combine %4, %5 : tex<2d, float, combined>
  %7 = call read(%6) : float
  %8 = tex_part %2 : tex<2d, float>
  %9 = tex_size %8 : uint2
  %10 = add %3, %7 : float
  return %10
}
"#;

#[test]
fn a_texture_with_its_own_sampler_is_two_parameters_where_nothing_is_both() {
    check(
        Lang::Hlsl,
        COMBINED,
        r#"
        param @c.texture: tex<2d, float>[4] in handle bind(t 0 0)
        param @c.sampler: sampler[4] in handle bind(s 0 0)
        param @t: tex<2d, float> in handle bind(t 0 4)
        param @s: sampler in handle bind(s 0 4)
        fn read#0(%0: uint) -> float {
          %1 = elem_ptr @c.texture, %0 : ptr<handle, tex<2d, float>>
          %2 = load %1 : tex<2d, float>
          %3 = elem_ptr @c.sampler, %0 : ptr<handle, sampler>
          %4 = load %3 : sampler
          %5 = tex_sample.level %2, %4, zero<float2>, float(0.0) : float
          return %5
        }
        fn read#1() -> float {
          %0 = load @t : tex<2d, float>
          %1 = load @s : sampler
          %2 = tex_sample.level %0, %1, zero<float2>, float(0.0) : float
          return %2
        }
        fn main(%0/i: uint) -> float {
          %1 = call read#0(%0) : float
          %2 = call read#1() : float
          %3 = add %1, %2 : float
          return %3
        }
        "#,
    );
}

#[test]
fn a_texture_with_its_own_sampler_stays_one_parameter_in_spirv() {
    check(
        Lang::Spirv,
        COMBINED,
        r#"
        param @c: tex<2d, float, combined>[4] in handle bind(descriptor 0 0)
        param @t: tex<2d, float> in handle bind(descriptor 0 1)
        param @s: sampler in handle bind(descriptor 0 2)
        fn read#0(%0: uint) -> float {
          %1 = elem_ptr @c, %0 : ptr<handle, tex<2d, float, combined>>
          %2 = load %1 : tex<2d, float, combined>
          %3 = tex_sample.level %2, zero<float2>, float(0.0) : float
          return %3
        }
        fn read#1() -> float {
          %0 = load @t : tex<2d, float>
          %1 = load @s : sampler
          %2 = tex_sample.level %0, %1, zero<float2>, float(0.0) : float
          return %2
        }
        fn main(%0/i: uint) -> float {
          %1 = call read#0(%0) : float
          %2 = call read#1() : float
          %3 = add %1, %2 : float
          return %3
        }
        "#,
    );
}

const HEAPS: &str = r#"
param @h: uint2 in uniform
fn main() -> uint {
  %0 = load @h : uint2
  %1 = nonuniform %0 : uint2
  %2 = descriptor %1 : bytes<ro>
  %3 = byte_load %2, uint(0) : uint
  %4 = descriptor %1 : tex<2d, float, combined>
  %5 = tex_sample.level %4, zero<float2>, float(0.0) : float
  %6 = cast %5 : uint
  %7 = add %3, %6 : uint
  return %7
}
"#;

#[test]
fn numbers_name_elements_of_the_heaps_of_d3d() {
    check(
        Lang::Hlsl,
        HEAPS,
        r#"
        struct GlobalParams { h: uint2 }
        heap @__slang_resource_heap#0: bytes<ro>[] in handle
        heap @__slang_resource_heap#1: tex<2d, float>[] in handle
        heap @__slang_resource_heap#2: sampler[] in handle
        param @globalParams: cbuffer<$GlobalParams, target> in handle bind(b 0 0)
        fn main() -> uint {
          %0 = load @globalParams : cbuffer<$GlobalParams, target>
          %1 = const_ptr %0 : ptr<uniform, $GlobalParams>
          %2 = field_ptr.0 %1 : ptr<uniform, uint2>
          %3 = load %2 : uint2
          %4 = swizzle.x %3 : uint
          %5 = nonuniform %4 : uint
          %6 = swizzle.y %3 : uint
          %7 = nonuniform %6 : uint
          %8 = elem_ptr @__slang_resource_heap#0, %5 : ptr<handle, bytes<ro>>
          %9 = load %8 : bytes<ro>
          %10 = byte_load %9, uint(0) : uint
          %11 = elem_ptr @__slang_resource_heap#1, %5 : ptr<handle, tex<2d, float>>
          %12 = load %11 : tex<2d, float>
          %13 = elem_ptr @__slang_resource_heap#2, %7 : ptr<handle, sampler>
          %14 = load %13 : sampler
          %15 = tex_sample.level %12, %14, zero<float2>, float(0.0) : float
          %16 = cast %15 : uint
          %17 = add %10, %16 : uint
          return %17
        }
        "#,
    );
}

#[test]
fn every_type_of_descriptor_has_an_array_of_its_own() {
    let text = r#"
param @h: uint2 in uniform
fn main() -> uint {
  %0 = load @h : uint2
  %1 = swizzle.x %0 : uint
  %2 = descriptor_heap uint(2) : bytes<ro>[]
  %3 = elem %2, %1 : bytes<ro>
  %4 = byte_load %3, uint(0) : uint
  %5 = descriptor_heap uint(2) : tex<2d, float>[]
  %6 = elem %5, %1 : tex<2d, float>
  %7 = tex_load %6, zero<int2>, int(0) : float
  %8 = descriptor_heap uint(2) : bytes<ro>[]
  %9 = elem %8, uint(3) : bytes<ro>
  %10 = byte_load %9, uint(4) : uint
  %11 = cast %7 : uint
  %12 = add %4, %11 : uint
  %13 = add %12, %10 : uint
  return %13
}
"#;
    check(
        Lang::Spirv,
        text,
        r#"
        struct GlobalParams { h: uint2 }
        heap @__slang_resource_heap#0: bytes<ro>[] in handle bind(descriptor 1 2)
        heap @__slang_resource_heap#1: tex<2d, float>[] in handle bind(descriptor 1 2)
        param @globalParams: cbuffer<$GlobalParams, target> in handle bind(descriptor 0 0)
        fn main() -> uint {
          %0 = load @globalParams : cbuffer<$GlobalParams, target>
          %1 = const_ptr %0 : ptr<uniform, $GlobalParams>
          %2 = field_ptr.0 %1 : ptr<uniform, uint2>
          %3 = load %2 : uint2
          %4 = swizzle.x %3 : uint
          %5 = elem_ptr @__slang_resource_heap#0, %4 : ptr<handle, bytes<ro>>
          %6 = load %5 : bytes<ro>
          %7 = byte_load %6, uint(0) : uint
          %8 = elem_ptr @__slang_resource_heap#1, %4 : ptr<handle, tex<2d, float>>
          %9 = load %8 : tex<2d, float>
          %10 = tex_load %9, zero<int2>, int(0) : float
          %11 = elem_ptr @__slang_resource_heap#0, uint(3) : ptr<handle, bytes<ro>>
          %12 = load %11 : bytes<ro>
          %13 = byte_load %12, uint(4) : uint
          %14 = cast %10 : uint
          %15 = add %7, %14 : uint
          %16 = add %15, %13 : uint
          return %16
        }
        "#,
    );
    let attachments = text.replace("tex<2d, float>", "tex<subpass, float>");
    let attachments = attachments.replace("tex_load %6, zero<int2>, int(0)", "subpass_load %6");
    let why = "slag does not support a subpass input that a number names in glsl yet";
    assert_eq!(refused(Lang::Glsl, &attachments), format!("S0001: {why}\n"));
    let why = "slag does not support resources that a pair of numbers names in metal yet";
    assert!(refused(Lang::Metal, HEAPS).starts_with(&format!("S0001: {why}\n")));
}

/// The format belongs to the member, not to the block around it.
#[test]
fn images_keep_the_format_of_their_member() {
    check(
        Lang::Spirv,
        "struct S { a: tex<2d, float4, rw>[2] format(rgba8), b: tex<2d, float4, rw> }
param @s: $S in handle
param @t: tex<2d, float4, rw> in handle format(rgba16f)
fn main(%0: uint, %1: uint2) -> void {
  %2 = field_ptr.0 @s : ptr<handle, tex<2d, float4, rw>[2]>
  %3 = elem_ptr %2, %0 : ptr<handle, tex<2d, float4, rw>>
  %4 = load %3 : tex<2d, float4, rw>
  tex_store %4, %1, zero<float4>
  %5 = field_ptr.1 @s : ptr<handle, tex<2d, float4, rw>>
  %6 = load %5 : tex<2d, float4, rw>
  tex_store %6, %1, zero<float4>
  %7 = load @t : tex<2d, float4, rw>
  tex_store %7, %1, zero<float4>
  return
}
",
        "param @s.a: tex<2d, float4, rw>[2] in handle bind(descriptor 0 0) format(rgba8)
param @s.b: tex<2d, float4, rw> in handle bind(descriptor 0 1)
param @t: tex<2d, float4, rw> in handle bind(descriptor 0 2) format(rgba16f)
fn main(%0: uint, %1: uint2) -> void {
  %2 = elem_ptr @s.a, %0 : ptr<handle, tex<2d, float4, rw>>
  %3 = load %2 : tex<2d, float4, rw>
  tex_store %3, %1, zero<float4>
  %4 = load @s.b : tex<2d, float4, rw>
  tex_store %4, %1, zero<float4>
  %5 = load @t : tex<2d, float4, rw>
  tex_store %5, %1, zero<float4>
  return
}
",
    );
}

/// What a block takes is named by its global, and what it gives is used as it comes.
#[test]
fn blocks_take_and_give_resources() {
    let text = r#"
param @t: tex<2d, float4> in handle bind(texture 0 0)
param @both: tex<2d, float4, combined> in handle bind(texture 0 1)
fn main(%0: float2) -> float4 {
  %1 = load @t : tex<2d, float4>
  %2 = load @both : tex<2d, float4, combined>
  %3 = asm "%x = OpImage image_type(0) $1; OpNop; result = OpCopyObject image_type(0) %x" %1, %2 : tex<2d, float4>
  %4 = call read(%3) : float4
  return %4
}
fn read(%0: tex<2d, float4>) -> float4 noinline {
  %1 = asm "result = OpImageFetch sampled_type(0) $1 #1" undef<float4>, %0 : float4
  return %1
}
entry fragment "main" main
"#;
    check(
        Lang::Spirv,
        text,
        r#"
param @t: tex<2d, float4> in handle bind(descriptor 0 0)
param @both: tex<2d, float4, combined> in handle bind(descriptor 0 1)
fn main(%0: float2) -> float4 {
  %1 = load @t : tex<2d, float4>
  %2 = load @both : tex<2d, float4, combined>
  %3 = asm "%x = OpImage image_type(0) $1; OpNop; result = OpCopyObject image_type(0) %x" %1, %2 : tex<2d, float4>
  %4 = asm "result = OpImageFetch sampled_type(0) $1 #1" undef<float4>, %3 : float4
  return %4
}
entry fragment "main" main
"#,
    );
}

/// A function cannot pass on what the text of the target gives, unless it is a part of its caller.
#[test]
fn text_of_the_target_gives_resources() {
    let text = r#"
param @all: tex<2d, float4>[4] in handle bind(t 0 0)
fn pick(%0: int, %1: tex<2d, float4>[4]) -> tex<2d, float4> {
  %2 = native "vv+ pick\n$1[$0]" %0, %1 : tex<2d, float4>
  return %2
}
fn read(%0: tex<2d, float4>) -> float4 noinline {
  %1 = native_read "v+ read\nfirst($0)" %0 : float4
  return %1
}
fn main(%0: int) -> float4 {
  %1 = load @all : tex<2d, float4>[4]
  %2 = call pick(%0, %1) : tex<2d, float4>
  %3 = call read(%2) : float4
  return %3
}
entry fragment "main" main
"#;
    check(
        Lang::Hlsl,
        text,
        r#"
param @all: tex<2d, float4>[4] in handle bind(t 0 0)
fn main(%0: int) -> float4 {
  %1 = load @all : tex<2d, float4>[4]
  %2 = native "vv+ pick\n$1[$0]" %0, %1 : tex<2d, float4>
  %3 = native_read "v+ read\nfirst($0)" %2 : float4
  return %3
}
entry fragment "main" main
"#,
    );
}

/// Nobody knows what the instructions of a block do with a texture that has never been set, unless its author says that they do nothing.
#[test]
fn blocks_want_resources_that_are_set() {
    let text = |promise: &str| {
        format!(
            r#"
fn main(%0: float2) -> float4 {{
  %1 = asm "{promise}result = OpImageFetch sampled_type(0) $1 $2" undef<float4>, undef<tex<2d, float4>>, %0 : float4
  return %1
}}
entry fragment "main" main
"#
        )
    };
    assert_eq!(refused(Lang::Spirv, &text("")), UNSET);
    check(
        Lang::Spirv,
        &text("[valid] "),
        r#"
fn main(%0: float2) -> float4 {
  return undef<float4>
}
entry fragment "main" main
"#,
    );
}

#[test]
fn an_instruction_names_the_same_function_after_others_got_new_ones() {
    check(
        Lang::Spirv,
        r#"
fn unused(%0/x: float) -> float {
  return %0
}
fn put(%0/to: bytes<rw>, %1/x: float) -> void {
  byte_store %0, uint(0), %1
  return
}
fn decoded(%0/block: ptr<device, uint>, %1/at: uint[2], %2/inside: uint[2]) -> float {
  %3 = load %0 : uint
  %4 = cast %3 : float
  return %4
}
param @a: bytes<rw> in handle bind(descriptor 0 0)
param @b: bytes<rw> in handle bind(descriptor 1 0)
fn main(%0/i: uint) -> void {
  %1 = load @a : bytes<rw>
  %2 = load @b : bytes<rw>
  call put(%1, float(1.0))
  call put(%2, float(2.0))
  %3 = splat float(1.0) : coopmat<float, 4, 4, sum, subgroup>
  %4 = tensor_new : tensor_layout<2, repeat>
  %5 = tensor_decode decoded(%1, uint(0), %3, %4) : coopmat<float, 4, 4, sum, subgroup>
  %6 = elem %5, %0 : float
  call put(%2, %6)
  return
}
"#,
        r#"
        param @a: bytes<rw> in handle bind(descriptor 0 0)
        param @b: bytes<rw> in handle bind(descriptor 0 1)
        fn unused(%0/x: float) -> float {
          return %0
        }
        fn decoded(%0/block: ptr<device, uint>, %1/at: uint[2], %2/inside: uint[2]) -> float {
          %3 = load %0 : uint
          %4 = cast %3 : float
          return %4
        }
        fn put#2(%0/x: float) -> void {
          %1 = load @a : bytes<rw>
          byte_store %1, uint(0), %0
          return
        }
        fn put#3(%0/x: float) -> void {
          %1 = load @b : bytes<rw>
          byte_store %1, uint(0), %0
          return
        }
        fn main(%0/i: uint) -> void {
          call put#2(float(1.0))
          call put#3(float(2.0))
          %1 = splat float(1.0) : coopmat<float, 4, 4, sum, subgroup>
          %2 = tensor_new : tensor_layout<2, repeat>
          %3 = load @a : bytes<rw>
          %4 = tensor_decode decoded(%3, uint(0), %1, %2) : coopmat<float, 4, 4, sum, subgroup>
          %5 = elem %4, %0 : float
          call put#3(%5)
          return
        }
        "#,
    );
}
