//! What the names of other languages are called here.
//!
//! Without this, somebody who writes `mix` would hear that `min` is the nearest name, and get another function.

use crate::meaning::Wanted;
use slag_base::{Text, text};

/// Functions that take the same arguments in the same order here.
const FUNCTIONS: &[(&str, &str)] = &[
    ("mix", "lerp"),
    ("inversesqrt inverseSqrt", "rsqrt"),
    ("dFdx dfdx dpdx", "ddx"),
    ("dFdy dfdy dpdy", "ddy"),
    ("dFdxFine dpdxFine", "ddx_fine"),
    ("dFdyFine dpdyFine", "ddy_fine"),
    ("dFdxCoarse dpdxCoarse", "ddx_coarse"),
    ("dFdyCoarse dpdyCoarse", "ddy_coarse"),
    ("roundEven", "rint"),
    ("floatBitsToInt", "asint"),
    ("floatBitsToUint", "asuint"),
    ("intBitsToFloat uintBitsToFloat", "asfloat"),
    ("bitCount countOneBits popcount", "countbits"),
    ("bitfieldReverse reverseBits reverse_bits", "reversebits"),
    ("findMSB firstLeadingBit", "firstbithigh"),
    ("findLSB firstTrailingBit", "firstbitlow"),
    (
        "barrier workgroupBarrier",
        "GroupMemoryBarrierWithGroupSync",
    ),
    ("storageBarrier", "DeviceMemoryBarrierWithGroupSync"),
    ("memoryBarrier", "AllMemoryBarrier"),
    ("memoryBarrierShared", "GroupMemoryBarrier"),
    (
        "memoryBarrierBuffer memoryBarrierImage",
        "DeviceMemoryBarrier",
    ),
    ("atomicAdd", "InterlockedAdd"),
    ("atomicMin", "InterlockedMin"),
    ("atomicMax", "InterlockedMax"),
    ("atomicAnd", "InterlockedAnd"),
    ("atomicOr", "InterlockedOr"),
    ("atomicXor", "InterlockedXor"),
    ("subgroupAdd", "WaveActiveSum"),
    ("subgroupMul", "WaveActiveProduct"),
    ("subgroupMin", "WaveActiveMin"),
    ("subgroupMax", "WaveActiveMax"),
    ("subgroupAll", "WaveActiveAllTrue"),
    ("subgroupAny", "WaveActiveAnyTrue"),
    ("subgroupElect", "WaveIsFirstLane"),
    ("subgroupBallot", "WaveActiveBallot"),
    ("subgroupBroadcast", "WaveReadLaneAt"),
    ("subgroupBroadcastFirst", "WaveReadLaneFirst"),
    ("subgroupExclusiveAdd", "WavePrefixSum"),
    ("subgroupExclusiveMul", "WavePrefixProduct"),
];

/// Functions that are written in another way here.
const WAYS: &[(&str, &str)] = &[
    (
        "mod",
        "'fmod(x, y)' has the sign of 'x'. For that of 'y' write 'x - y * floor(x / y)'",
    ),
    (
        "matrixCompMult",
        "'a * b' multiplies each element of a matrix with the one at the same place",
    ),
    ("greaterThan", "'a > b' compares each component of a vector"),
    ("lessThan", "'a < b' compares each component of a vector"),
    (
        "greaterThanEqual",
        "'a >= b' compares each component of a vector",
    ),
    (
        "lessThanEqual",
        "'a <= b' compares each component of a vector",
    ),
    ("equal", "'a == b' compares each component of a vector"),
    ("notEqual", "'a != b' compares each component of a vector"),
    ("not", "'!a' turns each component of a vector around"),
    (
        "atomicExchange",
        "'InterlockedExchange(place, value, old)' stores the old value in 'old'",
    ),
    (
        "atomicCompSwap",
        "'InterlockedCompareExchange(place, compare, value, old)' stores the old value in 'old'",
    ),
    (
        "texture textureSample",
        "a texture has a method for this, as in 't.Sample(sampler, uv)'. A 'Sampler2D' needs no sampler, as in 't.Sample(uv)'",
    ),
    (
        "textureLod textureSampleLevel",
        "a texture has a method for this, as in 't.SampleLevel(sampler, uv, level)'",
    ),
    (
        "textureGrad textureSampleGrad",
        "a texture has a method for this, as in 't.SampleGrad(sampler, uv, dx, dy)'",
    ),
    (
        "textureGather",
        "a texture has a method for this, as in 't.Gather(sampler, uv)'",
    ),
    (
        "texelFetch textureLoad",
        "a texture has a method for this, as in 't.Load(int3(place, level))'",
    ),
    (
        "textureSize textureDimensions imageSize",
        "a texture has a method for this, as in 't.GetDimensions(width, height)'",
    ),
    (
        "imageLoad",
        "a texture is read like an array, as in 'image[place]'",
    ),
    (
        "imageStore textureStore",
        "a texture is written like an array, as in 'image[place] = value'",
    ),
    (
        "arrayLength",
        "a buffer has a method for this, as in 'b.GetDimensions(count, stride)'",
    ),
];

/// Variables of GLSL, with the semantic for the same value.
const INPUTS: &[(&str, &str)] = &[
    ("gl_FragCoord", "SV_Position"),
    ("gl_VertexIndex", "SV_VulkanVertexID"),
    ("gl_VertexID", "SV_VertexID"),
    ("gl_InstanceIndex", "SV_VulkanInstanceID"),
    ("gl_InstanceID", "SV_InstanceID"),
    ("gl_GlobalInvocationID", "SV_DispatchThreadID"),
    ("gl_LocalInvocationID", "SV_GroupThreadID"),
    ("gl_LocalInvocationIndex", "SV_GroupIndex"),
    ("gl_WorkGroupID", "SV_GroupID"),
    ("gl_FrontFacing", "SV_IsFrontFace"),
    ("gl_PrimitiveID", "SV_PrimitiveID"),
    ("gl_SampleID", "SV_SampleIndex"),
    ("gl_SampleMaskIn", "SV_Coverage"),
    ("gl_PointCoord", "SV_PointCoord"),
    ("gl_ViewIndex", "SV_ViewID"),
    ("gl_BaryCoordEXT", "SV_Barycentrics"),
    ("gl_TessCoord", "SV_DomainLocation"),
    ("gl_SubgroupSize", "SV_WaveLaneCount"),
    ("gl_SubgroupInvocationID", "SV_WaveLaneIndex"),
];
const OUTPUTS: &[(&str, &str)] = &[
    ("gl_Position", "SV_Position"),
    ("gl_FragColor", "SV_Target"),
    ("gl_FragDepth", "SV_Depth"),
    ("gl_SampleMask", "SV_Coverage"),
    ("gl_PointSize", "SV_PointSize"),
    ("gl_ClipDistance", "SV_ClipDistance"),
    ("gl_CullDistance", "SV_CullDistance"),
    ("gl_Layer", "SV_RenderTargetArrayIndex"),
    ("gl_ViewportIndex", "SV_ViewportArrayIndex"),
    ("gl_TessLevelOuter", "SV_TessFactor"),
    ("gl_TessLevelInner", "SV_InsideTessFactor"),
];
/// Variables of GLSL that are functions here.
const CALLS: &[(&str, &str)] = &[
    ("gl_HelperInvocation", "IsHelperLane()"),
    ("gl_LaunchIDEXT", "DispatchRaysIndex()"),
    ("gl_LaunchSizeEXT", "DispatchRaysDimensions()"),
    ("gl_WorldRayOriginEXT", "WorldRayOrigin()"),
    ("gl_WorldRayDirectionEXT", "WorldRayDirection()"),
    ("gl_ObjectRayOriginEXT", "ObjectRayOrigin()"),
    ("gl_ObjectRayDirectionEXT", "ObjectRayDirection()"),
    ("gl_RayTminEXT", "RayTMin()"),
    ("gl_HitTEXT", "RayTCurrent()"),
    ("gl_InstanceCustomIndexEXT", "InstanceID()"),
];

fn find(table: &[(&str, &'static str)], name: &str) -> Option<&'static str> {
    let row = table.iter().find(|r| r.0.split(' ').any(|n| n == name))?;
    Some(row.1)
}

/// Says what a name of another language is called here, if it could stand at its place. The second text can replace it as it is.
pub(crate) fn explain(name: &str, wanted: Wanted) -> Option<(Text, Option<Text>)> {
    let is_value = matches!(wanted, Wanted::Value | Wanted::Like(_));
    // These words have no other meaning in C.
    let is_word = matches!(name, "char" | "short" | "long" | "signed" | "unsigned");
    if (!is_value || is_word)
        && let Some(meant) = type_named(name)
    {
        let help = text!("Slang writes this type as '{meant}'");
        return Some((help, Some(meant)));
    }
    if matches!(wanted, Wanted::Called | Wanted::Any) {
        if let Some(meant) = find(FUNCTIONS, name) {
            let help = text!("Slang calls this function '{meant}'");
            return Some((help, Some(Text::from(meant))));
        }
        if let Some(way) = find(WAYS, name) {
            return Some((Text::from(way), None));
        }
    }
    if is_value || wanted == Wanted::Any {
        if let Some(meant) = find(CALLS, name) {
            let help = text!("Slang has a function for this, '{meant}'");
            return Some((help, Some(Text::from(meant))));
        }
        let part = |table, what| {
            let meant = find(table, name)?;
            Some(text!("an entry point {what} with the semantic '{meant}'"))
        };
        let help = part(INPUTS, "gets this in a parameter")
            .or_else(|| part(OUTPUTS, "gives this in a result"))?;
        return Some((help, None));
    }
    None
}

/// The name that a type of C, GLSL, WGSL or Metal has here.
fn type_named(name: &str) -> Option<Text> {
    if let Some(meant) = scalar(name) {
        return Some(Text::from(meant));
    }
    if let Some((of, size)) = name.split_once("vec") {
        return vector(of, size);
    }
    if let Some((of, size)) = name.split_once("mat") {
        return matrix(of, size);
    }
    let texture = |of: &str, kind: &str| {
        let elem = element(of)?;
        let shape = match kind {
            "1D" | "2D" | "3D" | "1DArray" | "2DArray" => kind,
            _ => return None,
        };
        Some(text!("RWTexture{shape}<{elem}4>"))
    };
    if let Some((of, kind)) = name.split_once("image") {
        return texture(of, kind);
    }
    None
}

fn scalar(name: &str) -> Option<&'static str> {
    Some(match name {
        "char" | "i8" => "int8_t",
        "short" | "i16" => "int16_t",
        "long" | "i64" => "int64_t",
        "uchar" | "u8" => "uint8_t",
        "ushort" | "u16" => "uint16_t",
        "ulong" | "u64" => "uint64_t",
        "unsigned" | "u32" => "uint",
        "signed" | "i32" => "int",
        "f16" => "half",
        "f32" => "float",
        "f64" => "double",
        "sampler" => "SamplerState",
        "sampler_comparison" => "SamplerComparisonState",
        "atomic_int" => "Atomic<int>",
        "atomic_uint" => "Atomic<uint>",
        _ => return None,
    })
}

/// What the letters before `vec`, `mat` and `image` say about the elements.
fn element(prefix: &str) -> Option<&'static str> {
    match prefix {
        "" => Some("float"),
        "i" => Some("int"),
        "u" => Some("uint"),
        "b" => Some("bool"),
        "d" => Some("double"),
        // These have a letter and the number of bits, as the types of WGSL.
        "f16" | "f64" | "i8" | "i16" | "i64" | "u8" | "u16" | "u64" => scalar(prefix),
        _ => None,
    }
}

/// WGSL says at the end what the elements are.
fn split_size<'a>(of: &'a str, size: &'a str) -> Option<(&'static str, &'a str)> {
    let last = match size.strip_suffix(['f', 'h', 'i', 'u']) {
        Some(rest) if of.is_empty() => (&size[rest.len()..], rest),
        _ => return Some((element(of)?, size)),
    };
    Some(match last {
        ("f", rest) => ("float", rest),
        ("h", rest) => ("half", rest),
        ("i", rest) => ("int", rest),
        (_, rest) => ("uint", rest),
    })
}

fn vector(of: &str, size: &str) -> Option<Text> {
    let (elem, size) = split_size(of, size)?;
    matches!(size, "2" | "3" | "4").then(|| text!("{elem}{size}"))
}

fn matrix(of: &str, size: &str) -> Option<Text> {
    let (elem, size) = split_size(of, size)?;
    let (a, b) = size.split_once('x').unwrap_or((size, size));
    let fits = |n: &str| matches!(n, "2" | "3" | "4");
    (fits(a) && fits(b)).then(|| text!("{elem}{a}x{b}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use slag_ir::System;

    /// The pages show what somebody gets for each name, and that the names which are offered exist.
    #[test]
    fn every_name_is_on_a_page() {
        const PAGES: [&str; 2] = [
            include_str!("../../slag/tests/messages/names_of_other_languages.slang"),
            include_str!("../../slag/tests/messages/ways_of_other_languages.slang"),
        ];
        let is_shown = |name: &str| {
            let is_letter = |c: char| c.is_alphanumeric() || c == '_';
            let words = |p: &'static str| p.split(move |c| !is_letter(c));
            PAGES.into_iter().flat_map(words).any(|w| w == name)
        };
        for table in [FUNCTIONS, WAYS, INPUTS, OUTPUTS, CALLS] {
            for name in table.iter().flat_map(|r| r.0.split(' ')) {
                assert!(is_shown(name), "{name}");
            }
        }
        for (name, semantic) in INPUTS.iter().chain(OUTPUTS) {
            assert!(System::from_semantic(semantic).is_some(), "{name}");
        }
    }

    #[test]
    fn a_name_that_only_looks_like_a_type_is_left_alone() {
        for name in [
            "vec",
            "vec5",
            "vec3x",
            "ivec3f",
            "vector",
            "material",
            "mat5",
            "mat4x",
            "mat4x5",
            "imageSize",
            "myvec3",
        ] {
            assert_eq!(type_named(name), None, "{name}");
        }
    }
}
