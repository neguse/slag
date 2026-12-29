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
    ("subgroupQuadAny", "QuadAny"),
    ("subgroupQuadAll", "QuadAll"),
    ("helperInvocationEXT", "IsHelperLane"),
    ("SetMeshOutputsEXT", "SetMeshOutputCounts"),
    ("beginInvocationInterlockARB", "beginInvocationInterlock"),
    ("endInvocationInterlockARB", "endInvocationInterlock"),
    ("sparseTexelsResidentARB", "CheckAccessFullyMapped"),
    ("float16BitsToInt16", "asint16"),
    ("float16BitsToUint16", "asuint16"),
    ("int16BitsToFloat16 uint16BitsToFloat16", "asfloat16"),
    ("doubleBitsToInt64", "bit_cast<int64_t>"),
    ("doubleBitsToUint64", "bit_cast<uint64_t>"),
    ("int64BitsToDouble uint64BitsToDouble", "bit_cast<double>"),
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
    (
        "textureClampARB",
        "a texture has a method for this, as in 't.Sample(sampler, uv, offset, clamp)'",
    ),
    (
        "sparseTextureARB",
        "a texture has a method for this, as in 't.Sample(sampler, uv, offset, clamp, status)'",
    ),
    (
        "sparseTexelFetchARB",
        "a texture has a method for this, as in 't.Load(int3(place, level), offset, status)'",
    ),
    (
        "sparseImageLoadARB",
        "a texture has a method for this, as in 'image.Load(place, status)'",
    ),
    (
        "coopMatLoad coopMatLoadNV",
        "the type of the matrix has a function for this, as in 'M.Load<linalg.CoopMatMatrixLayout.RowMajor>(buffer, start, stride)'",
    ),
    (
        "coopMatStore coopMatStoreNV",
        "a matrix has a method for this, as in 'm.Store<linalg.CoopMatMatrixLayout.RowMajor>(buffer, start, stride)'",
    ),
    (
        "atomicLoad atomicStore",
        "a variable of the type 'Atomic<T>' has methods for this, as in 'a.load()' and 'a.store(value)'",
    ),
    (
        "EmitVertex EmitStreamVertex",
        "a geometry shader has a parameter such as 'inout TriangleStream<T> stream', and 'stream.Append(vertex)' gives it a vertex",
    ),
    (
        "EndPrimitive EndStreamPrimitive",
        "a geometry shader has a parameter such as 'inout TriangleStream<T> stream', and 'stream.RestartStrip()' ends a strip",
    ),
    (
        "EmitMeshTasksEXT",
        "'DispatchMesh(x, y, z, payload)' starts the mesh shaders and says what they get",
    ),
    (
        "demote",
        "'discard' does the same, because the shader goes on for the derivatives of its neighbours",
    ),
    (
        "expectEXT",
        "write only its first argument, because the other one only helps to optimize",
    ),
    ("assumeEXT", "remove it, because it only helps to optimize"),
];

/// Types that take other arguments here.
const KINDS: &[(&str, &str)] = &[
    (
        "coopmat fcoopmatNV icoopmatNV ucoopmatNV",
        "Slang has the type 'linalg.CoopMat<T, scope, rows, columns, use>' for this",
    ),
    (
        "coopvecNV",
        "Slang has the type 'CoopVec<T, length>' for this",
    ),
];

/// Variables of GLSL that are parameters or results here.
const VALUES: &[(&str, &str)] = &[
    (
        "gl_in",
        "an entry point gets its vertices in a parameter, as in 'triangle T vertices[3]' or 'InputPatch<T, 3> patch'",
    ),
    (
        "gl_out",
        "the result of a hull shader is the point that it makes",
    ),
    (
        "gl_MeshVerticesEXT gl_MeshVerticesNV",
        "a mesh shader has a parameter for this, as in 'out vertices T vertices[64]'",
    ),
    (
        "gl_MeshPrimitivesEXT gl_MeshPrimitivesNV",
        "a mesh shader has a parameter for this, as in 'out primitives T primitives[64]'",
    ),
    (
        "gl_PrimitiveTriangleIndicesEXT gl_PrimitiveIndicesNV",
        "a mesh shader has a parameter for this, as in 'out indices uint3 triangles[64]'",
    ),
    (
        "gl_PrimitiveLineIndicesEXT",
        "a mesh shader has a parameter for this, as in 'out indices uint2 lines[64]'",
    ),
    (
        "gl_PrimitivePointIndicesEXT",
        "a mesh shader has a parameter for this, as in 'out indices uint points[64]'",
    ),
    (
        "gl_BaryCoordNoPerspEXT",
        "an entry point gets this in a parameter such as 'noperspective float3 corners : SV_Barycentrics'",
    ),
];
/// Constants of GLSL.
const CONSTANTS: &[(&str, &str)] = &[
    ("gl_ScopeDevice", "MemoryScope.Device"),
    ("gl_ScopeWorkgroup", "MemoryScope.Workgroup"),
    ("gl_ScopeSubgroup", "MemoryScope.Subgroup"),
    ("gl_ScopeInvocation", "MemoryScope.Invocation"),
    ("gl_ScopeQueueFamily", "MemoryScope.QueueFamily"),
    ("gl_SemanticsRelaxed", "MemoryOrder.Relaxed"),
    ("gl_SemanticsAcquire", "MemoryOrder.Acquire"),
    ("gl_SemanticsRelease", "MemoryOrder.Release"),
    ("gl_SemanticsAcquireRelease", "MemoryOrder.AcquireRelease"),
    ("gl_MatrixUseA", "linalg.CoopMatMatrixUse.MatrixA"),
    ("gl_MatrixUseB", "linalg.CoopMatMatrixUse.MatrixB"),
    (
        "gl_MatrixUseAccumulator",
        "linalg.CoopMatMatrixUse.MatrixAccumulator",
    ),
    (
        "gl_CooperativeMatrixLayoutRowMajor",
        "linalg.CoopMatMatrixLayout.RowMajor",
    ),
    (
        "gl_CooperativeMatrixLayoutColumnMajor",
        "linalg.CoopMatMatrixLayout.ColumnMajor",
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
    ("gl_PrimitiveID gl_PrimitiveIDIn", "SV_PrimitiveID"),
    ("gl_DrawID gl_DrawIDARB", "SV_DrawIndex"),
    ("gl_BaseVertex gl_BaseVertexARB", "SV_StartVertexLocation"),
    (
        "gl_BaseInstance gl_BaseInstanceARB",
        "SV_StartInstanceLocation",
    ),
    ("gl_ShadingRateEXT", "SV_ShadingRate"),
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
    ("gl_FragColor gl_FragData", "SV_Target"),
    ("gl_PrimitiveShadingRateEXT", "SV_ShadingRate"),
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
    ("gl_LaunchIDEXT gl_LaunchIDNV", "DispatchRaysIndex()"),
    (
        "gl_LaunchSizeEXT gl_LaunchSizeNV",
        "DispatchRaysDimensions()",
    ),
    (
        "gl_WorldRayOriginEXT gl_WorldRayOriginNV",
        "WorldRayOrigin()",
    ),
    (
        "gl_WorldRayDirectionEXT gl_WorldRayDirectionNV",
        "WorldRayDirection()",
    ),
    (
        "gl_ObjectRayOriginEXT gl_ObjectRayOriginNV",
        "ObjectRayOrigin()",
    ),
    (
        "gl_ObjectRayDirectionEXT gl_ObjectRayDirectionNV",
        "ObjectRayDirection()",
    ),
    ("gl_RayTminEXT gl_RayTminNV", "RayTMin()"),
    (
        "gl_HitTEXT gl_HitTNV gl_RayTmaxEXT gl_RayTmaxNV",
        "RayTCurrent()",
    ),
    (
        "gl_InstanceCustomIndexEXT gl_InstanceCustomIndexNV",
        "InstanceID()",
    ),
    ("gl_HitKindEXT gl_HitKindNV", "HitKind()"),
    ("gl_GeometryIndexEXT", "GeometryIndex()"),
    ("gl_IncomingRayFlagsEXT gl_IncomingRayFlagsNV", "RayFlags()"),
    (
        "gl_ObjectToWorldEXT gl_ObjectToWorldNV",
        "ObjectToWorld4x3()",
    ),
    (
        "gl_WorldToObjectEXT gl_WorldToObjectNV",
        "WorldToObject4x3()",
    ),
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
    if !is_value && let Some(way) = find(KINDS, name) {
        return Some((Text::from(way), None));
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
        if let Some(meant) = find(CONSTANTS, name) {
            let help = text!("Slang calls this constant '{meant}'");
            return Some((help, Some(Text::from(meant))));
        }
        if let Some(way) = find(VALUES, name) {
            return Some((Text::from(way), None));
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
        "sampler_comparison" | "samplerShadow" => "SamplerComparisonState",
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
        "f16" | "f32" | "f64" | "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64" => {
            scalar(prefix)
        }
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
        let tables = [
            FUNCTIONS, WAYS, KINDS, VALUES, CONSTANTS, INPUTS, OUTPUTS, CALLS,
        ];
        for table in tables {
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
