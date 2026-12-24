//! What the source calls the types of its parameters.
//!
//! A module of SPIR-V has the same type for many kinds of buffers, so tools that show parameters to people look for these names.

use slag_base::{Names, Text, text};
use slag_ir::*;

/// Notes the type of every parameter, before passes replace the types of the source.
pub fn note_types(m: &mut Module<Mono>, names: &mut Names) {
    for id in m.globals.ids() {
        if m.globals[id].kind != GlobalKind::Param {
            continue;
        }
        let name = name_of(m, names, m.globals[id].ty, 0);
        let name = marked(&name);
        m.globals[id].called = Some(names.add(&name));
    }
}

/// The first word in small letters, with a colon before what it is of.
///
/// This form comes from DXC, and tools compare the first word.
pub fn marked(name: &str) -> Text {
    let (head, of) = name.split_at(name.find('<').unwrap_or(name.len()));
    let mut out = Text::new();
    for c in head.chars() {
        out.push(c.to_ascii_lowercase());
    }
    if !of.is_empty() {
        out.push(':');
    }
    out.push_str(of);
    out
}

/// How deep types are followed. Types that contain each other more often are refused later.
const DEEP: u32 = 32;

fn name_of(m: &Module<Mono>, names: &Names, t: TypeId, depth: u32) -> Text {
    if depth > DEEP {
        return Text::new();
    }
    let of = |t: TypeId| name_of(m, names, t, depth + 1);
    match m.types.get(t) {
        Type::Scalar(s) => s.name().into(),
        Type::Vector(s, n) => text!("vector<{},{n}>", s.name()),
        Type::Matrix {
            scalar, rows, cols, ..
        } => text!("matrix<{},{rows},{cols}>", scalar.name()),
        Type::Array { elem, len, .. } => text!("array<{},{len}>", of(elem)),
        Type::RuntimeArray { elem, .. } | Type::LateArray { elem, .. } => {
            text!("runtime_array<{}>", of(elem))
        }
        Type::Struct(s) => {
            let name = names.get(m.structs[s].name);
            // The arguments of a generic type are not a part of its name.
            name.split('<').next().unwrap_or(name).into()
        }
        Type::ConstantBuffer { elem, .. } => text!("cbuffer<{}>", of(elem)),
        Type::ParameterBlock { elem, .. } => text!("ParameterBlock<{}>", of(elem)),
        Type::StructuredBuffer { elem, access, .. } => {
            text!("{}StructuredBuffer<{}>", prefix(access), of(elem))
        }
        Type::ByteBuffer { access } => text!("{}ByteAddressBuffer", prefix(access)),
        Type::Sampler { compare: true } => "SamplerComparisonState".into(),
        Type::Sampler { .. } => "SamplerState".into(),
        Type::AccelerationStructure => "RaytracingAccelerationStructure".into(),
        Type::Untyped { .. } => "__DynamicResource".into(),
        Type::Texture(t) => texture(&t),
        _ => Text::new(),
    }
}

fn prefix(access: Access) -> &'static str {
    match access {
        Access::ReadWrite | Access::Write => "RW",
        Access::Ordered => "RasterizerOrdered",
        Access::Append => "Append",
        Access::Consume => "Consume",
        Access::Read | Access::MinMip | Access::MipRegion => "",
    }
}

/// Storage images have the names of other textures here, because SPIR-V has different types for these.
fn texture(t: &Texture) -> Text {
    let kind = match (t.access, t.combined) {
        (_, true) => "Sampler",
        (Access::MinMip | Access::MipRegion, _) => "FeedbackTexture",
        _ => "Texture",
    };
    let shape = match t.shape {
        TexShape::Buffer if t.access == Access::Ordered => return "RWBuffer".into(),
        TexShape::Buffer => return "Buffer".into(),
        TexShape::Subpass => "SubpassInput",
        TexShape::D1 => "1D",
        TexShape::D2 => "2D",
        TexShape::D3 => "3D",
        TexShape::Cube => "Cube",
    };
    let kind = match t.shape {
        TexShape::Subpass => "",
        _ => kind,
    };
    let order = match t.access {
        Access::Ordered => "RasterizerOrdered",
        _ => "",
    };
    let samples = if t.multisample { "MS" } else { "" };
    let array = if t.array { "Array" } else { "" };
    text!("{order}{kind}{shape}{samples}{array}")
}
