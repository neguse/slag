//! Numbers for small modules: offsets under each set of rules, bindings on each target, and what is reported.

use slag_base::{Diags, Names};
use slag_ir::*;
use slag_layout::{
    Class, Layouts, Options, Shape, Shift, Size, VarLayout, assign_with, json, reflect::Reflection,
};
use std::fmt::Write;

struct Made {
    module: Module<Mono>,
    names: Names,
    layouts: Layouts,
    diags: Diags,
}

const MAIN: &str = "
fn main() -> void { return }
entry compute \"main\" main threads 1 1 1";

fn make(options: Options, source: &str) -> Made {
    let mut names = Names::new();
    let mut module = parse(source, &mut names).unwrap_or_else(|e| panic!("{e}"));
    let mut diags = Diags::new();
    let layouts = assign_with(&mut module, &options, &names, &mut diags);
    Made {
        module,
        names,
        layouts,
        diags,
    }
}
fn target(lang: Lang) -> Options {
    let mut platform = Platform::new(lang);
    if lang == Lang::Hlsl {
        // From version 5.1 on there are spaces for registers.
        platform.version = (6, 0);
    }
    Options::new(platform)
}
/// Direct3D without a shader model, which has no register spaces.
fn old_d3d() -> Options {
    let mut o = target(Lang::Hlsl);
    o.platform.version = (0, 0);
    o
}

impl Made {
    fn global(&self, name: &str) -> GlobalId {
        let mut all = self.module.globals.iter();
        let found = all.find(|(_, g)| self.names.get(g.name) == name);
        found.unwrap_or_else(|| panic!("no global {name}")).0
    }
    fn show(&self, bindings: &[Binding]) -> String {
        let texts: Vec<String> = bindings
            .iter()
            .map(|b| match b.set {
                0 => format!("{}{}", b.class.name(), b.index),
                s => format!("{}{}.{s}", b.class.name(), b.index),
            })
            .collect();
        texts.join("+")
    }
    /// All parameters with their bindings, as the passes see them.
    fn bindings(&self) -> String {
        let mut out = String::new();
        for g in self.module.globals.as_slice() {
            write!(
                out,
                "{}={} ",
                self.names.get(g.name),
                self.show(&g.bindings)
            )
            .unwrap();
        }
        out.trim_end().to_string()
    }
    fn member(&self, global: &str, path: &[u32]) -> String {
        self.show(&self.layouts.binding(self.global(global), path))
    }
    fn codes(&self) -> Vec<String> {
        self.diags
            .iter()
            .map(|d| format!("{}", d.code).trim_matches(['[', ']']).to_string())
            .collect()
    }
}

/// Offsets of the members of the first struct, then its size and alignment.
fn offsets(m: &mut Made, rules: Rules) -> String {
    let ty = m.module.types.add(Type::Struct(StructId(0)));
    let id = m.layouts.of(&m.module, ty, rules, &mut m.diags);
    let t = &m.layouts.types[id];
    assert_eq!(t.rules, rules);
    let Shape::Struct(fields) = &t.shape else {
        panic!("not a struct")
    };
    let mut out = String::new();
    for f in fields {
        write!(out, "{} ", f.bytes()).unwrap();
    }
    write!(out, "size {} align {}", t.size(), t.align).unwrap();
    out
}

#[test]
fn each_set_of_rules_places_the_same_members_differently() {
    let source = "
struct S { a: float, b: float3, c: float, d: bool3, e: $Inner[2], f: float2x3c, g: half3x2, h: uint8_t, i: double }
struct Inner { a: float2, b: half }";
    let mut m = make(target(Lang::Spirv), source);
    for (rules, want) in [
        (Rules::Scalar, "0 4 16 20 32 56 80 92 96 size 104 align 8"),
        (
            Rules::Std140,
            "0 16 28 32 48 80 128 176 184 size 192 align 16",
        ),
        (
            Rules::Std430,
            "0 16 28 32 48 80 104 116 120 size 128 align 16",
        ),
        (
            Rules::D3dConstant,
            "0 4 16 20 32 64 112 148 152 size 160 align 16",
        ),
        (
            Rules::D3dStructured,
            "0 4 16 20 32 56 80 92 96 size 104 align 8",
        ),
        (
            Rules::Metal,
            "0 16 32 36 40 72 96 108 112 size 128 align 16",
        ),
        (Rules::C, "0 4 16 20 24 48 72 84 88 size 96 align 8"),
    ] {
        assert_eq!(offsets(&mut m, rules), want, "{}", rules.name());
    }
    assert!(m.diags.is_empty());
}

/// DXC prints these places for the same struct in a structured buffer, and there its code reads.
#[test]
fn a_struct_in_a_structured_buffer_of_d3d_ends_at_a_multiple_of_its_alignment() {
    let source = "
struct S { a: $Inner, b: float, c: $Inner[2], d: half }
struct Inner { a: double, b: float }";
    let mut m = make(target(Lang::Hlsl), source);
    for (rules, want) in [
        (Rules::D3dStructured, "0 16 24 56 size 64 align 8"),
        (Rules::Scalar, "0 12 16 44 size 46 align 8"),
    ] {
        assert_eq!(offsets(&mut m, rules), want, "{}", rules.name());
    }
}

/// HLSL lets a field use the last part of the register of a `float3`, and Metal has a vector without padding for that.
#[test]
fn a_field_can_use_the_padding_of_a_vector_in_metal() {
    let source = "
struct S { a: float3 note(offset(0)), b: float note(offset(12)), c: float3 note(offset(16)), d: float4 note(offset(32)), e: float note(offset(44)) }";
    let mut m = make(target(Lang::Metal), source);
    let text = offsets(&mut m, Rules::Metal);
    assert_eq!(text, "0 12 16 32 44 size 48 align 16");
    // `e` is really inside of `d`.
    assert_eq!(m.codes(), ["S0700"]);
}

#[test]
fn buffers_follow_the_rules_in_their_types() {
    let source = format!(
        "
struct S {{ a: float, b: float3, c: float[2] }}
param @a: structured<$S, ro, std140> in handle
param @b: structured<$S, ro, scalar> in handle
param @c: structured<$S, ro, target> in handle
param @d: cbuffer<$S, std430> in handle
param @e: cbuffer<$S, target> in handle
param @f: structured<$S, ro, target> in handle entry 0{MAIN}"
    );
    let mut c_constants = target(Lang::Spirv);
    c_constants.platform.constant_rules = Some(Rules::C);
    let mut c_rules = c_constants.clone();
    c_rules.platform.storage_rules = Some(Rules::C);
    for (options, want) in [
        (target(Lang::Spirv), "64 24 48 48 64 48"),
        // A structured buffer has the same rules for all entry points and for one of them.
        (c_constants, "64 24 48 48 24 48"),
        (c_rules, "64 24 24 48 24 24"),
        // The others have one layout for each kind of buffer.
        (target(Lang::Hlsl), "24 24 24 36 36 24"),
    ] {
        let m = make(options, &source);
        let sizes = m.layouts.globals.iter().map(|(_, g)| {
            let contents = match &m.layouts.types[g.layout].shape {
                Shape::Buffer { elem } => *elem,
                Shape::Container { contents, .. } => contents.layout,
                shape => panic!("{shape:?}"),
            };
            m.layouts.types[contents].size().to_string()
        });
        assert_eq!(sizes.collect::<Vec<_>>().join(" "), want);
    }
}

#[test]
fn pointers_lead_to_what_the_code_of_the_target_reads() {
    let source = format!(
        "
struct S {{ a: bool, b: float3, c: bool, d: half }}
param @p: ptr<device, $S> in uniform{MAIN}"
    );
    let mut c_rules = target(Lang::Spirv);
    c_rules.platform.storage_rules = Some(Rules::C);
    let mut dx_rules = target(Lang::Spirv);
    dx_rules.platform.storage_rules = Some(Rules::D3dStructured);
    for (options, want) in [
        (target(Lang::Spirv), "0 4 16 20 size 22"),
        (dx_rules, "0 4 16 20 size 22"),
        (c_rules, "0 4 16 18 size 20"),
        (target(Lang::Metal), "0 4 16 18 size 20"),
        (target(Lang::Interp), "0 4 16 18 size 20"),
    ] {
        let mut m = make(options, &source);
        let ty = m.module.types.add(Type::Struct(StructId(0)));
        let id = m.layouts.pointee(ty, Space::Device, Origin::Same).unwrap();
        let t = &m.layouts.types[id];
        let Shape::Struct(fields) = &t.shape else {
            panic!("not a struct")
        };
        let places: Vec<String> = fields.iter().map(|f| f.bytes().to_string()).collect();
        assert_eq!(format!("{} size {}", places.join(" "), t.size()), want);
    }
}

#[test]
fn a_function_and_a_null_pointer_have_the_room_of_an_address() {
    let source = "
struct S { a: int, b: $F, c: float2, d: $N[2], e: float }
struct F note(function) { }
struct N note(null) { }";
    for (lang, rules, want) in [
        (Lang::Spirv, Rules::Scalar, "0 8 16 24 40 size 44 align 8"),
        (Lang::Wgsl, Rules::Wgsl, "0 8 16 24 40 size 48 align 8"),
        (
            Lang::Hlsl,
            Rules::D3dStructured,
            "0 8 16 24 40 size 48 align 8",
        ),
        (Lang::Metal, Rules::Metal, "0 8 16 24 40 size 48 align 8"),
    ] {
        let mut m = make(target(lang), source);
        assert_eq!(offsets(&mut m, rules), want, "{rules:?}");
    }
}

#[test]
fn empty_structs_and_arrays_take_no_bytes() {
    let source = "
struct S { a: $Empty, b: float, c: $Empty[4], d: float[0], e: float }
struct Empty { }";
    let mut m = make(target(Lang::Spirv), source);
    for rules in [Rules::Scalar, Rules::Std430, Rules::D3dConstant, Rules::C] {
        let text = offsets(&mut m, rules);
        assert!(text.starts_with("0 0 "), "{}: {text}", rules.name());
    }
}

const PARAMS: &str = "
struct Light { color: float4, shadow: tex<2d, float4>, filter: sampler }
param @t: tex<2d, float4> in handle
param @s: sampler in handle
param @u: structured<float, rw, target> in handle
param @cb: cbuffer<$Light, target> in handle
param @block: block<$Light, target> in handle
param @both: tex<2d, float4, combined>[2] in handle
param @loose: $Light in handle
param @x: float in uniform
param @last: bytes<ro> in handle";

#[test]
fn parameters_are_numbered_in_the_order_of_the_source() {
    let source = format!("{PARAMS}{MAIN}");
    for (options, want) in [
        (
            target(Lang::Spirv),
            "t=descriptor1 s=descriptor2 u=descriptor3 cb=descriptor4 block=descriptor0.1 both=descriptor7 loose= x= last=descriptor10",
        ),
        (
            target(Lang::Hlsl),
            "t=t0 s=s0 u=u0 cb=b1 block=b0.1 both=t2+s2 loose= x= last=t5",
        ),
        (
            old_d3d(),
            "t=t0 s=s0 u=u0 cb=b1 block=b2 both=t3+s3 loose= x= last=t6",
        ),
        (
            target(Lang::Metal),
            "t=texture0 s=sampler0 u=buffer1 cb=buffer2 block=buffer3 both=texture2+sampler2 loose= x= last=buffer4",
        ),
        (
            target(Lang::Wgsl),
            "t=descriptor1 s=descriptor2 u=descriptor3 cb=descriptor4 block=descriptor0.1 both=descriptor7+descriptor8 loose= x= last=descriptor11",
        ),
    ] {
        let m = make(options, &source);
        assert_eq!(m.bindings(), want, "{:?}", m.layouts.options.platform);
        assert!(m.diags.is_empty(), "{:?}", m.diags);
    }
}

#[test]
fn members_with_resources_have_bindings_of_their_own() {
    let source = format!("{PARAMS}{MAIN}");
    let paths = [
        ("cb", 1),
        ("cb", 2),
        ("block", 1),
        ("block", 2),
        ("loose", 1),
        ("loose", 2),
    ];
    for (options, want) in [
        (
            target(Lang::Spirv),
            "descriptor5 descriptor6 descriptor1.1 descriptor2.1 descriptor8 descriptor9",
        ),
        (target(Lang::Hlsl), "t1 s1 t0.1 s0.1 t4 s4"),
        (old_d3d(), "t1 s1 t2 s2 t5 s5"),
    ] {
        let m = make(options, &source);
        let have: Vec<String> = paths.iter().map(|(g, i)| m.member(g, &[*i])).collect();
        assert_eq!(have.join(" "), want);
        // Data has offsets instead.
        assert_eq!(m.member("loose", &[0]), "");
        assert_eq!(m.member("loose", &[7]), "");
    }
}

#[test]
fn loose_data_shares_one_buffer() {
    let source = format!(
        "
param @a: float in uniform
param @t: tex<2d, float4> in handle
param @b: float3 in uniform{MAIN}"
    );
    let m = make(target(Lang::Spirv), &source);
    assert_eq!(m.bindings(), "a= t=descriptor1 b=");
    let place = m.layouts.scope.offsets[0];
    assert_eq!((place.index, place.set), (Size::ZERO, 0));
    let b = m.global("b");
    assert_eq!(m.layouts.globals[b].bytes(), Size::new(16));
    let buffer = m.layouts.scope.buffer.unwrap();
    assert!(matches!(
        m.layouts.types[buffer].shape,
        Shape::Container { .. }
    ));
}

#[test]
fn places_from_the_source_come_first() {
    let source = format!(
        "
param @a: tex<2d, float4> in handle
param @b: tex<2d, float4> in handle note(binding(0 0) register(\"t1\"))
param @c: tex<2d, float4>[2] in handle
param @d: tex<2d, float4> in handle note(binding(2 0) register(\"t0\" \"space2\"))
param @e: sampler in handle{MAIN}"
    );
    let m = make(target(Lang::Spirv), &source);
    assert_eq!(
        m.bindings(),
        "a=descriptor1 b=descriptor0 c=descriptor3 d=descriptor2 e=descriptor4"
    );
    let m = make(target(Lang::Hlsl), &source);
    assert_eq!(m.bindings(), "a=t0 b=t1 c=t2 d=t0.2 e=s0");
}

#[test]
fn fields_start_where_the_source_puts_them() {
    let source = "
struct S { a: float note(byte(16)), b: float, c: float2 note(byte(0)), d: float }";
    for (lang, want) in [
        (Lang::Spirv, "16 20 0 8 size 24 align 8"),
        (Lang::Glsl, "16 20 0 8 size 24 align 8"),
        // The other targets have no word for it.
        (Lang::Hlsl, "0 4 8 16 size 24 align 8"),
    ] {
        let mut m = make(target(lang), source);
        assert_eq!(offsets(&mut m, Rules::Std430), want, "{lang:?}");
        assert!(m.diags.is_empty());
    }
    let codes = |fields: &str, lang| {
        let mut m = make(target(lang), &format!("struct S {{ {fields} }}"));
        offsets(&mut m, Rules::Std430);
        assert!(m.diags.iter().all(|d| !d.help.is_empty()));
        m.codes()
    };
    let crooked = "a: float, b: float3 note(byte(20))";
    assert_eq!(codes(crooked, Lang::Spirv), ["S0700"]);
    let shared = "a: float2, b: float note(byte(4))";
    assert_eq!(codes(shared, Lang::Spirv), ["S0700"]);
    let shared = "a: float2 note(offset(0)), b: float note(offset(4))";
    assert_eq!(codes(shared, Lang::Hlsl), ["S0700"]);
}

#[test]
fn a_register_takes_all_descriptors_that_its_type_needs() {
    let source = format!(
        "
struct Mixed {{ t: tex<2d, float4>, data: float4 }}
param @a: structured<uint, append, target> in handle note(register(\"u0\"))
param @b: cbuffer<$Mixed, target> in handle note(register(\"b2\"))
param @c: tex<2d, float4> in handle{MAIN}"
    );
    for lang in [Lang::Spirv, Lang::Glsl, Lang::Wgsl] {
        let m = make(target(lang), &source);
        // The counter of the first one is at 1, and the texture in the second one at 3.
        assert_eq!(m.bindings(), "a=descriptor0 b=descriptor2 c=descriptor4");
        assert_eq!(m.member("b", &[0]), "descriptor3");
        assert_eq!(m.codes(), ["E39029", "E39029"]);
    }
}

#[test]
fn data_beside_parameters_with_descriptors_gets_a_free_one() {
    let source = "
param @first: structured<float, rw, target> in handle
param @data: float4 in uniform entry 0
param @chosen: tex<2d, float4> in handle entry 0 note(binding(3 0))
param @free: tex<2d, float4> in handle entry 0
fn main() -> void { return }
entry compute \"main\" main threads 1 1 1 params(@data, @chosen, @free)";
    let m = make(target(Lang::Wgsl), source);
    assert_eq!(
        m.bindings(),
        "first=descriptor0 data= chosen=descriptor3 free=descriptor2"
    );
    let place = m.layouts.entries[EntryId(0)].scope.offsets[0];
    assert_eq!((place.index, place.set), (Size::new(1), 0));
    // Elsewhere the data are push constants.
    let m = make(target(Lang::Spirv), source);
    assert_eq!(
        m.bindings(),
        "first=descriptor0 data= chosen=descriptor3 free=descriptor1"
    );
}

#[test]
fn hosts_can_move_registers_and_the_buffer_of_loose_data() {
    let source = format!(
        "
param @x: float in uniform note(implicit)
param @t: tex<2d, float4> in handle note(register(\"t1\"))
param @u: structured<float, rw, target> in handle note(register(\"u1\"))
param @s: sampler in handle{MAIN}"
    );
    let mut o = target(Lang::Spirv);
    for (class, by) in [
        (BindClass::ResourceRegister, 10),
        (BindClass::UnorderedRegister, 20),
        (BindClass::ConstantRegister, 30),
    ] {
        o.shifts.push(Shift {
            class,
            set: None,
            by,
        });
    }
    let m = make(o, &source);
    assert_eq!(m.member("t", &[]), "descriptor11");
    assert_eq!(m.member("u", &[]), "descriptor21");
    assert_eq!(m.layouts.scope.offsets[0].index, Size::new(30));

    let mut o = target(Lang::Spirv);
    o.globals = Some((7, 3));
    let place = make(o, &source).layouts.scope.offsets[0];
    assert_eq!((place.index, place.set), (Size::new(7), 3));
}

/// The next compiler refuses two resources at one place, so an array counts with all of its elements also where the host moves it.
#[test]
fn moved_arrays_keep_all_of_their_places() {
    let source = format!(
        "
param @list: tex<2d, float4>[2] in handle note(register(\"t0\"))
param @next: tex<2d, float4> in handle{MAIN}"
    );
    for (lang, expected) in [
        (Lang::Hlsl, "list=t3 next=t5"),
        (Lang::Metal, "list=texture3 next=texture5"),
        (Lang::Spirv, "list=descriptor3 next=descriptor4"),
    ] {
        let mut o = target(lang);
        o.shifts.push(Shift {
            class: BindClass::ResourceRegister,
            set: None,
            by: 3,
        });
        assert_eq!(make(o, &source).bindings(), expected);
    }
}

const STAGES: &str = "
struct In { position: float3 io(POSITION 0), uv: float2[2] io(TEXCOORD 0) }
struct Out { position: float4 sys(SV_Position 0), frame: float3x2c io(FRAME 0), id: uint io(ID 0 flat) }
struct Chosen { a: float4 io(A 0) note(location(3)), b: float2 io(B 0) note(location(1)) }
param @camera: float4x4c in uniform entry 0
param @map: tex<2d, float4> in handle entry 0
fn vertex(%0/i: $In, %1/n: uint sys(SV_VertexID 0)) -> $Out { return zero<$Out> }
fn pixel(%0/i: $Out, %1/c: $Chosen, %2/w: float io(W 0 sample)) -> float4 sys(SV_Target 2) { return zero<float4> }
entry vertex \"vertex\" vertex params(0, @camera, 1, @map)
entry fragment \"pixel\" pixel";

#[test]
fn values_between_stages_get_locations() {
    let m = make(target(Lang::Spirv), STAGES);
    assert!(m.diags.is_empty(), "{:?}", m.diags);
    let locations = |layout| {
        let Shape::Struct(fields) = &m.layouts.types[layout].shape else {
            panic!("not a struct")
        };
        fields.iter().map(|f| f.location()).collect::<Vec<_>>()
    };
    let vertex = &m.layouts.entries[EntryId(0)];
    assert_eq!(locations(vertex.params[0].layout), [Some(0), Some(1)]);
    assert_eq!(vertex.params[2].location(), None);
    let out = vertex.result.as_ref().unwrap().layout;
    assert_eq!(locations(out), [None, Some(0), Some(2)]);
    assert!(!vertex.sample_rate);
    let pixel = &m.layouts.entries[EntryId(1)];
    assert_eq!(locations(pixel.params[1].layout), [Some(3), Some(1)]);
    // Places inside a struct count from its start, and what follows comes after all of it.
    assert_eq!(pixel.params[1].location(), Some(3));
    assert_eq!(pixel.params[2].location(), Some(7));
    assert!(pixel.sample_rate);
}

/// Direct3D counts what passes between stages by its order, but nothing else says where a color goes.
#[test]
fn a_color_goes_where_its_location_says_on_every_target() {
    let source = "
struct Free { a: float4 io(A 0) note(location(2)), b: float4 io(B 0) note(location(0) index(0)), c: float4 io(C 0) note(location(0) index(1)) }
struct Named { a: float4 sys(SV_Target 3) note(location(2)), b: float4 sys(SV_Target 1) note(location(0)) }
struct Passed { a: float4 io(A 0) note(location(2)), b: float4 io(B 0) note(location(0)) }
fn free() -> $Free { return zero<$Free> }
fn named() -> $Named { return zero<$Named> }
fn passed() -> $Passed { return zero<$Passed> }
entry fragment \"free\" free
entry fragment \"named\" named
entry vertex \"passed\" passed";
    let at = |lang| {
        let m = make(target(lang), source);
        assert_eq!(m.codes(), Vec::<String>::new());
        let places = |k| {
            let e = &m.layouts.entries[EntryId(k)];
            let Shape::Struct(fields) = &m.layouts.types[e.result.as_ref().unwrap().layout].shape
            else {
                panic!("not a struct")
            };
            let place = |f: &VarLayout| {
                let o = f.offset(Class::Output).unwrap();
                (o.index.small().unwrap(), o.set)
            };
            fields.iter().map(place).collect::<Vec<_>>()
        };
        [places(0), places(1), places(2)]
    };
    for lang in [Lang::Spirv, Lang::Metal, Lang::Wgsl] {
        let free = vec![(2, 0), (0, 0), (0, 1)];
        assert_eq!(at(lang), [free, vec![(2, 0), (0, 0)], vec![(2, 0), (0, 0)]]);
    }
    // The second color goes to the next render target.
    let free = vec![(2, 0), (0, 0), (1, 0)];
    let counted = vec![(0, 0), (1, 0)];
    for lang in [Lang::Hlsl, Lang::Dxil] {
        assert_eq!(at(lang), [free.clone(), counted.clone(), counted.clone()]);
    }
}

#[test]
fn the_number_of_an_instance_has_a_location_between_stages() {
    let source = "
struct Out { position: float4 sys(SV_Position 0), id: uint sys(SV_InstanceID 0 flat), color: float4 io(COLOR 0) }
fn vertex(%0/id: uint sys(SV_InstanceID 0)) -> $Out { return zero<$Out> }
fn pixel(%0/i: $Out) -> float4 sys(SV_Target 0) { return zero<float4> }
entry vertex \"vertex\" vertex params(0)
entry fragment \"pixel\" pixel params(0)";
    for lang in [Lang::Spirv, Lang::Glsl, Lang::Wgsl] {
        let m = make(target(lang), source);
        let vertex = &m.layouts.entries[EntryId(0)];
        let pixel = &m.layouts.entries[EntryId(1)];
        // The hardware counts instances only for the vertex shader.
        assert_eq!(vertex.params[0].location(), None);
        for layout in [
            vertex.result.as_ref().unwrap().layout,
            pixel.params[0].layout,
        ] {
            let Shape::Struct(fields) = &m.layouts.types[layout].shape else {
                panic!("not a struct")
            };
            let have: Vec<_> = fields.iter().map(|f| f.location()).collect();
            assert_eq!(have, [None, Some(0), Some(1)], "{lang:?}");
        }
    }
}

#[test]
fn uniform_parameters_of_entry_points_go_where_the_target_has_room() {
    for (options, class) in [
        (target(Lang::Spirv), BindClass::PushConstant),
        (target(Lang::Hlsl), BindClass::ConstantRegister),
        (target(Lang::Metal), BindClass::MetalBuffer),
        (target(Lang::Wgsl), BindClass::Descriptor),
    ] {
        let m = make(options, STAGES);
        let scope = &m.layouts.entries[EntryId(0)].scope;
        let buffer = &m.layouts.types[scope.buffer.unwrap()];
        assert!(!buffer.count(Class::Bind(class)).is_zero(), "{class:?}");
    }
    assert_eq!(
        make(target(Lang::Spirv), STAGES).member("map", &[]),
        "descriptor0"
    );
}

#[test]
fn specialization_constants_get_numbers() {
    let source = format!(
        "
spec {none} @a: int = int(1)
spec 0 @b: int = int(1)
spec {none} @c: int = int(1){MAIN}",
        none = GlobalKind::UNNUMBERED
    );
    let m = make(target(Lang::Spirv), &source);
    let kinds: Vec<GlobalKind> = m.module.globals.iter().map(|(_, g)| g.kind).collect();
    assert_eq!(kinds, [1, 0, 2].map(GlobalKind::Specialization));
}

#[test]
fn mistakes_are_reported_with_the_numbers_of_upstream() {
    let t = "tex<2d, float4> in handle";
    for (options, params, want) in [
        (
            target(Lang::Hlsl),
            format!("param @a: {t} note(register(\"t0\"))\nparam @b: {t} note(register(\"t0\"))"),
            vec!["E39001"],
        ),
        (
            target(Lang::Spirv),
            format!("param @a: {t} note(binding(3 1))\nparam @b: {t} note(binding(3 1))"),
            vec!["E39001"],
        ),
        // The checker has said what is wrong with these.
        (
            target(Lang::Hlsl),
            format!(
                "param @a: {t} note(register(\"q0\"))\nparam @b: {t} note(register(\"t\"))\nparam @c: {t} note(register(\"t0\" \"t1\"))"
            ),
            vec![],
        ),
        // Whoever allows it for both means the same register.
        (
            target(Lang::Hlsl),
            format!(
                "param @a: {t} note(register(\"t0\") overlap)\nparam @b: {t} note(register(\"t0\") overlap)"
            ),
            vec![],
        ),
        (
            target(Lang::Spirv),
            format!("param @a: {t} note(register(\"t0\"))"),
            vec!["E39029"],
        ),
        (
            target(Lang::Spirv),
            "param @a: block<float4, target> in handle note(binding(1 0))".into(),
            vec!["E39015"],
        ),
        (
            target(Lang::Spirv),
            "param @a: float in uniform note(implicit binding(1 0))".into(),
            vec!["E31104", "E39019", "E39071"],
        ),
        (
            target(Lang::Spirv),
            format!("param @a: {t} entry 0 note(register(\"t0\"))"),
            vec!["E38010"],
        ),
    ] {
        let m = make(options, &format!("{params}{MAIN}"));
        assert_eq!(m.codes(), want, "{params}");
        for d in m.diags.iter() {
            assert!(!d.help.is_empty(), "{params}: no way to repair it");
        }
    }
    let m = make(
        target(Lang::Spirv),
        "
struct S { a: float4 io(A 0) note(location(1)), b: float4 io(B 0) }
fn main(%0/s: $S, %1/t: tex<2d, float4> io(T 0)) -> void { return }
entry fragment \"main\" main",
    );
    assert_eq!(m.codes(), ["E39023", "E39028"]);
}

#[test]
fn a_conflict_names_both_places() {
    let source = format!(
        "
param @first: sampler in handle note(binding(3 1))
param @second: sampler in handle note(binding(3 1)){MAIN}"
    );
    let m = make(target(Lang::Spirv), &source);
    let d = m.diags.iter().next().unwrap();
    assert!(d.message.contains("'first'") && d.message.contains("'second'"));
    assert!(d.labels.len() + d.notes.len() >= 2);
}

#[test]
fn what_does_not_fit_is_reported_instead_of_cut_off() {
    let t = "tex<2d, float4>";
    for (options, source) in [
        // The first array takes the registers up to the last.
        (
            target(Lang::Hlsl),
            format!("param @a: {t}[] in handle note(register(\"t0\"))\nparam @b: {t} in handle"),
        ),
        (
            target(Lang::Hlsl),
            format!("param @a: {t}[4000000000] in handle\nparam @b: {t}[4000000000] in handle"),
        ),
        (
            target(Lang::Spirv),
            "param @a: float4[4000000000][4000000000] in uniform".into(),
        ),
        (
            target(Lang::Spirv),
            "param @a: block<float4, target>[] in handle".into(),
        ),
    ] {
        let m = make(options, &format!("{source}{MAIN}"));
        assert_eq!(m.codes(), ["S0001"], "{source}");
    }
}

#[test]
fn deep_and_wide_types_end() {
    let mut deep = String::from("struct S0 { a: float }\n");
    for i in 1..5000 {
        writeln!(deep, "struct S{i} {{ a: $S{} }}", i - 1).unwrap();
    }
    let source = format!("{deep}param @a: $S4999 in uniform{MAIN}");
    assert_eq!(make(target(Lang::Spirv), &source).codes(), ["E39997"]);

    // Each level has twice the members of the one before.
    let mut wide = String::from("struct S0 { a: tex<2d, float4>, b: float io(A 0) }\n");
    for i in 1..100 {
        writeln!(wide, "struct S{i} {{ a: $S{0}, b: $S{0} }}", i - 1).unwrap();
    }
    for lang in Lang::ALL {
        let source = format!("{wide}param @a: $S20[3] in handle{MAIN}");
        assert!(make(target(lang), &source).diags.is_empty());
    }
    let m = make(
        target(Lang::Spirv),
        &format!("{wide}param @a: $S30 in handle{MAIN}"),
    );
    let r = Reflection::new(&m.module, m.layouts, &m.names);
    let mut diags = Diags::new();
    assert!(json::write(&r, &m.names, &mut diags).is_none());
    assert_eq!(diags.iter().next().unwrap().code.to_string(), "S0001");
    let source = wide.replace("a: tex<2d, float4>, ", "")
        + "fn main(%0/a: $S99) -> void { return }\nentry fragment \"main\" main";
    assert_eq!(make(target(Lang::Spirv), &source).codes(), ["S0001"]);
}

#[test]
fn reflection_knows_what_the_code_uses() {
    let source = "
param @a: tex<2d, float4> in handle
param @b: tex<2d, float4> in handle
param @c: tex<2d, float4>[] in handle
fn helper() -> void { %0 = load @b : tex<2d, float4>
  return }
fn main() -> void { call helper()
  return }
entry compute \"main\" main threads 1 1 1";
    let m = make(target(Lang::Hlsl), source);
    let mut r = Reflection::new(&m.module, m.layouts, &m.names);
    let entry = EntryId(0);
    let class = Class::Bind(BindClass::ResourceRegister);
    assert_eq!(r.uses(entry, class, 0, 1), None);
    r.record_uses(entry, &m.module, m.module.entries[entry].func);
    assert_eq!(r.uses(entry, class, 0, 0), Some(false));
    assert_eq!(r.uses(entry, class, 0, 1), Some(true));
    assert_eq!(r.uses(entry, class, 1, 5), Some(false));
}
