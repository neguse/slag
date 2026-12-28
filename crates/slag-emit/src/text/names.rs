//! Names of the output.
//!
//! A name is its spelling in the source, an underscore and a number: `color_0`, `color_1`.
//! No language has a word of that form, so only the names that stay as they are can clash with one.
//! `own` looks after those.

use slag_base::{Map, Set, Text, text};
use slag_ir::Lang;

/// Hands out names that are unique in the whole output.
///
/// Uniqueness is what lets the emitter find out by looking at a text whether it mentions a variable.
#[derive(Default)]
pub struct Namer {
    next: Map<Text, u32>,
    taken: Set<Text>,
    temps: u32,
}

impl Namer {
    /// Keeps a name from being handed out.
    pub fn reserve(&mut self, name: &str) {
        self.taken.insert(name.into());
    }
    /// Hands out a name as it is. Gives `false` when something else has it.
    pub fn take(&mut self, name: &str) -> bool {
        self.taken.insert(name.into())
    }
    /// A new name for something that the source calls `hint`.
    pub fn fresh(&mut self, hint: &str) -> Text {
        let base = scrub(hint);
        if base.is_empty() {
            return self.temp();
        }
        loop {
            let n = self.next.get_or_insert_with(base.clone(), || 0);
            let name = text!("{base}_{n}");
            *n += 1;
            if !self.taken.contains(&name) {
                return name;
            }
        }
    }
    /// A new name for something that has none in the source.
    pub fn temp(&mut self) -> Text {
        loop {
            self.temps += 1;
            let name = text!("_S{}", self.temps);
            if !self.taken.contains(&name) {
                return name;
            }
        }
    }
}

/// The most letters of a name that are kept. Compilers of GLSL refuse names of more than 1024.
pub(crate) const LONGEST: usize = 255;

/// Turns any text into an identifier that every language accepts.
///
/// GLSL and WGSL reserve names with two underscores in a row, so runs of them become one.
/// An underscore at the end is dropped because the number adds one.
fn scrub(hint: &str) -> Text {
    let mut out = Text::new();
    for c in hint.chars() {
        // Resources that were taken out of structs are named by the way to them, `scene.mats.base`.
        if c == '_' || c == '.' {
            if !out.ends_with('_') {
                out.push('_');
            }
        } else if c.is_ascii_alphanumeric() {
            if out.is_empty() && c.is_ascii_digit() {
                out.push('_');
            }
            out.push(c);
        } else {
            out.push_str(&text!("x{:X}", c as u32));
        }
    }
    out.truncate(LONGEST);
    let end = out.trim_end_matches('_').len();
    out.truncate(end);
    if out.starts_with("gl_") {
        out.insert_str(0, "x_");
    }
    out
}

/// Whether a name can stand in the output as it is, if the output has no other use for it.
pub fn is_usable(lang: Lang, name: &str) -> bool {
    let starts = name.bytes().next().is_some_and(|b| !b.is_ascii_digit());
    let is_main = lang == Lang::Glsl && name == "main";
    // The built-in variables of GLSL start like this.
    starts && !name.starts_with("gl_") && !is_main && !is_reserved(lang, name)
}

/// The same for a function.
pub fn is_usable_for_function(lang: Lang, name: &str) -> bool {
    // In the other languages a program can have its own version of a function of their library, and calls find it.
    let is_there = match lang {
        Lang::Glsl => has_word(FUNCTIONS_OF_GLSL, name),
        Lang::Hlsl | Lang::Dxil => has_word(FUNCTIONS_OF_HLSL, name),
        _ => false,
    };
    is_usable(lang, name) && !is_there
}

/// Whether an entry point cannot keep this name.
pub fn is_reserved(lang: Lang, name: &str) -> bool {
    let words = match lang {
        Lang::Metal => METAL,
        Lang::Wgsl => WGSL,
        Lang::Hlsl | Lang::Dxil => HLSL,
        _ => GLSL,
    };
    let first = name.bytes().next().unwrap_or(0);
    has_word(words, name)
        || lang == Lang::Metal && has_word(words_of_metal(first).0, name)
        || name.contains("__")
        || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Whether SPIRV-Cross cannot give this name to a function or a value when it writes Metal's language.
///
/// It writes the names of the library without saying where they come from, so a value with such a name hides a part of the library.
pub fn is_word_of_metal(name: &str) -> bool {
    let Some(&first) = name.as_bytes().first() else {
        return false;
    };
    let (own, library) = words_of_metal(first);
    let families = [
        "atomic_",
        "memory_order_",
        "pack_",
        "packed_",
        "quad_",
        "simd_",
        "simdgroup_",
        "unpack_",
    ];
    has_word(own, name) || has_word(library, name) || families.iter().any(|f| name.starts_with(f))
}

fn has_word(words: &str, name: &str) -> bool {
    words.split_ascii_whitespace().any(|w| is_of(w, name))
}

/// Whether a pattern stands for a name. `(a|b|)` in it is one of the words between the bars, here `a`, `b` or nothing, and `*` at one end is anything.
fn is_of(pattern: &str, name: &str) -> bool {
    if let Some(end) = pattern.strip_prefix('*') {
        return name.ends_with(end);
    }
    let Some((start, rest)) = pattern.split_once('(') else {
        return match pattern.strip_suffix('*') {
            Some(start) => name.starts_with(start),
            None => name == pattern,
        };
    };
    let (words, rest) = rest.split_once(')').unwrap_or((rest, ""));
    let Some(name) = name.strip_prefix(start) else {
        return false;
    };
    let mut ends = words.split('|').filter_map(|w| name.strip_prefix(w));
    ends.any(|end| is_of(rest, end))
}

/// The words that have a meaning in Metal's language and begin with this letter.
///
/// The first ones belong to the language or are types and qualifiers, so nothing can have such a name. The others are parts of its library.
/// All names of a module are looked up here, so each is compared with few words.
fn words_of_metal(first: u8) -> (&'static str, &'static str) {
    match first {
        b'a' => (
            "alignas alignof and and_eq array asm atomic_bool atomic_int atomic_uint auto",
            "abs access acos acosh address addsat all any as_type asin asinh assert atan atan2 \
             atanh",
        ),
        b'b' => ("bfloat bitand bitor bool break", "bias"),
        b'c' => (
            "case catch char char16_t char32_t class compl const const_cast constant constexpr \
             continue",
            "ceil clamp clz command_buffer compare_func component compute_pipeline_state coord \
             copysign cos cosh cospi cross ctz",
        ),
        b'd' => (
            "decltype default delete device discard_fragment do double dynamic_cast",
            "depth2d determinant dfdx dfdy distance distance_squared divide dot",
        ),
        b'e' => (
            "else enum explicit export extern",
            "enable_if exp exp10 exp2 extract_bits",
        ),
        b'f' => (
            "false float for fragment friend",
            "fabs faceforward fast fdim filter floor fma fmax fmax3 fmin fmin3 fmod fract frexp \
             fwidth",
        ),
        b'g' => (
            "goto",
            "get_sample_position gradient2d gradient3d gradientcube",
        ),
        b'h' => ("half", ""),
        b'i' => (
            "if inline int intersection",
            "ilogb imageblock insert_bits int16_t int32_t int64_t int8_t integral_constant \
             interpolant intersection_params intersection_query intersection_type \
             is_function_constant_defined is_null_texture is_same isfinite isinf isnan isnormal \
             isordered isunordered",
        ),
        b'k' => ("kernel", ""),
        b'l' => (
            "long",
            "ldexp length length_squared level lod_clamp log log10 log2",
        ),
        b'm' => (
            "main matrix mesh metal mutable",
            "mad max max3 max_anisotropy median3 mem_flags min min3 min_lod_clamp mix modf mulhi",
        ),
        b'n' => (
            "namespace new noexcept not not_eq nullptr",
            "nextafter normalize numeric_limits",
        ),
        b'o' => ("object object_data operator or or_eq", ""),
        b'p' => (
            "private protected public",
            "patch_control_point popcount pow powr precise ptrdiff_t",
        ),
        b'r' => (
            "ray_data register reinterpret_cast return",
            "ray raytracing reflect refract remove_cv render_pipeline_state reverse_bits rint \
             round rsqrt",
        ),
        b's' => (
            "sampler short signed sizeof static static_assert static_cast stitchable struct \
             switch",
            "saturate select sign signbit sin sincos sinh sinpi size_t smoothstep sqrt step \
             subsat",
        ),
        b't' => (
            "template texture this thread thread_local threadgroup threadgroup_imageblock throw \
             true try typedef typeid typename",
            "tan tanh tanpi texture1d texture2d texture3d texturecube threadgroup_barrier \
             transpose true_type trunc",
        ),
        b'u' => (
            "uchar uint ulong union unsigned ushort using",
            "uint16_t uint32_t uint64_t uint8_t",
        ),
        b'v' => ("vec vertex virtual visible void volatile", ""),
        b'w' => ("wchar_t while", ""),
        b'x' => ("xor xor_eq", ""),
        _ => ("", ""),
    }
}

// Each list is of words and patterns, as `is_of` reads them.

const WGSL: &str = "NULL Self abstract active alias alignas alignof as asm asm_fragment async attribute auto await \
become break case cast catch class co_await co_return co_yield coherent column_major common compile \
compile_fragment concept const const_assert const_cast consteval constexpr constinit continue continuing crate \
debugger decltype default delete demote demote_to_helper diagnostic discard do dynamic_cast else enable enum \
explicit export extends extern external fallthrough false filter final finally fn for friend from fxgroup get goto \
groupshared highp if impl implements import inline instanceof interface layout let loop lowp macro macro_rules \
match mediump meta mod module move mut mutable namespace new nil noexcept noinline nointerpolation non_coherent \
noncoherent noperspective null nullptr of operator override package packoffset partition pass patch pixelfragment \
precise precision premerge priv protected pub public RAY_FLAG_* RAY_QUERY_INTERSECTION_* readonly ref regardless \
register reinterpret_cast require \
requires resource restrict return self set shared sizeof smooth snorm static static_assert static_cast std struct \
subroutine super switch target template this thread_local throw trait true try type typedef typeid typename typeof \
union unless unorm unsafe unsized use using var varying virtual volatile wgsl where while with writeonly yield";
const HLSL: &str = "(ALL|UAV|GROUP_SHARED|NODE_INPUT|NODE_OUTPUT)_MEMORY AppendStructuredBuffer asm asm_fragment \
auto BARRIER_SEMANTIC_FLAG BlendState \
(bool|int|uint|dword|half|float|double|min10float|min16float|min12int|min16int|min16uint|int16_t|uint16_t|int32_t|uint32_t|int64_t|uint64_t|float16_t|float32_t|float64_t)(1|2|3|4|)(x1|x2|x3|x4|) \
break Buffer BuiltInTriangle(IntersectionAttributes|Positions) ByteAddressBuffer \
CANDIDATE_(TYPE|NON_OPAQUE_TRIANGLE|PROCEDURAL_PRIMITIVE) case catch cbuffer center centroid char class \
CLUSTER_ID_(CONSTANTS|INVALID) column_major COMMITTED_(STATUS|NOTHING|TRIANGLE_HIT|PROCEDURAL_PRIMITIVE_HIT) \
compile compile_fragment ComputeShader const const_cast ConstantBuffer ConsumeStructuredBuffer continue default \
delete DepthStencilState DepthStencilView discard do DomainShader dx dynamic_cast else \
EmptyNode(Input|Output|OutputArray) enum explicit export extern false FeedbackTexture2D(Array|) for friend fxgroup \
GeometryShader globallycoherent (Global|Local)RootSignature goto groupshared (GROUP|DEVICE|REORDER)_(SCOPE|SYNC) \
(Group|Thread)NodeOutputRecords HIT_KIND_(NONE|TRIANGLE_FRONT_FACE|TRIANGLE_BACK_FACE) hlsl Hullshader if in inline \
inout InputPatch (int8_t|uint8_t)4_packed interface line lineadj linear LineStream long matrix MEMORY_TYPE_FLAG \
mutable namespace new NodeOutput(Array|) nointerpolation noperspective null operator out OutputPatch packoffset \
pass pixelfragment PixelShader point PointStream precise private protected public RasterizerState RAY_FLAG \
RAY_FLAG_* RayDesc RayQuery RAYQUERY_FLAG RAYQUERY_FLAG_* RAYTRACING_PIPELINE_FLAG RAYTRACING_PIPELINE_FLAG_* \
RaytracingAccelerationStructure RaytracingPipelineConfig(1|) RaytracingShaderConfig register reinterpret_cast \
RenderTargetView reordercoherent (Resource|Sampler)DescriptorHeap return row_major \
(RW|)(DispatchNodeInputRecord|GroupNodeInputRecords|ThreadNodeInputRecord) \
(RW|RasterizerOrdered)(Buffer|StructuredBuffer|ByteAddressBuffer) \
(RW|RasterizerOrdered|)Texture(1D|2D|3D|Cube)(MS|)(Array|) sample sampler \
SAMPLER_FEEDBACK_(MIN_MIP|MIP_REGION_USED) sampler_state SamplerComparisonState SamplerState shared short signed \
sizeof snorm stateblock stateblock_state StateObjectConfig static static_cast std string struct StructuredBuffer \
SubobjectToExportsAssociation SubpassInput(MS|Type|) switch tbuffer Technique technique technique10 technique11 \
template texture TextureBuffer this throw triangle triangleadj TriangleStream \
(Triangle|ProceduralPrimitive)HitGroup true try typedef typeid typename uniform union unorm unsigned using vector \
vertexfragment VertexShader virtual vk void volatile wchar_t while";
/// The functions of HLSL's library. DXC takes them for every call whose arguments fit, whatever the program declares, so nobody could call the one of the program.
const FUNCTIONS_OF_HLSL: &str = "abort abs AcceptHitAndEndSearch acos AddUint64 all (All|Device|Group)MemoryBarrier(WithGroupSync|) \
AllocateRayQuery and any as(double|float|int|uint|float16|int16|uint16) asin atan(2|) Barrier CallShader ceil \
CheckAccessFullyMapped clamp clip ClusterID cos(h|) countbits CreateResourceFromHeap cross D3DCOLORtoUBYTE4 \
dd(x|y)(_coarse|_fine|) DebugBreak degrees determinant DispatchMesh DispatchRays(Dimensions|Index) distance \
dot(2add|4add_i8packed|4add_u8packed|) dst errorf EvaluateAttribute(AtSample|Centroid|Snapped) exp(2|) f16tof32 \
f32tof16 faceforward firstbit(high|low) floor fma fmod frac frexp fwidth GeometryIndex GetAttributeAtVertex \
GetGroupWave(Count|Index) GetRemainingRecursionLevels GetRenderTargetSample(Count|Position) HitKind IgnoreHit \
Instance(ID|Index) Interlocked(Add|And|Exchange|Max|Min|Or|Xor) InterlockedCompare(Exchange|Store)(FloatBitwise|) \
is(finite|inf|nan|normal) IsHelperLane ldexp length lerp lit log(2|10|) mad max min modf msad4 mul \
NonUniformResourceIndex normalize ObjectRay(Direction|Origin) ObjectToWorld(3x4|4x3|) or pack_(clamp_|)(s8|u8) pow \
PrimitiveIndex printf Process(2DQuad|Quad|Tri)TessFactors(Avg|Max|Min) ProcessIsolineTessFactors Quad(All|Any) \
QuadReadAcross(Diagonal|X|Y) QuadReadLaneAt radians RayFlags RayT(Current|Min) rcp reflect refract ReportHit \
reversebits round rsqrt saturate select SetMeshOutputCounts sign sin(cos|h|) smoothstep source_mark sqrt step \
tan(h|) tex(1D|2D|3D|CUBE)(bias|grad|lod|proj|) TraceRay transpose TriangleObjectPositions trunc \
unpack_(s8s16|s8s32|u8u16|u8u32) WaveActive(AllEqual|AllTrue|AnyTrue|Ballot|BitAnd|BitOr|BitXor|CountBits) \
WaveActive(Max|Min|Product|Sum) WaveGetLane(Count|Index) WaveIsFirstLane WaveMatch \
WaveMultiPrefix(BitAnd|BitOr|BitXor|CountBits|Product|Sum) WavePrefix(CountBits|Product|Sum) WaveReadLane(At|First) \
WorldRay(Direction|Origin) WorldToObject(3x4|4x3|)";
// `main` is not here, because every entry point of GLSL has this name.
const GLSL: &str = "active *AMD *ARB *ARM asm atomic_uint attribute bool break buffer (b|d|f|h|i|u|)vec(2|3|4) case \
cast centroid class coherent common const continue coopmat default \
(device|queuefamily|workgroup|subgroup|shadercall)coherent discard do double (d|)mat(2|3|4)(x2|x3|x4|) else enum \
*EXT extern external f(16|32|64)mat(2|3|4)(x2|x3|x4|) false filter fixed flat float (float|bfloat)(16|32|64)_t for \
GL_* goto half highp *HUAWEI (i8|i16|i32|i64|u8|u16|u32|u64|f16|f32|f64|bf16)vec(2|3|4) if in inline inout input \
int interface (int|uint)(8|16|32|64)_t invariant (i|u|)subpassInput(MS|) \
(i|u|i64|u64|f16|)(sampler|texture|image)(1D|2D|3D|Cube|2DRect|Buffer|1DArray|2DArray|CubeArray|2DMS|2DMSArray) \
*KHR layout local_size_(x|y|z) long lowp mediump namespace noinline nonprivate noperspective *NV *NVX *OES out \
output partition patch precise precision public *QCOM readonly resource restrict return sample sampler \
sampler(1D|2D|Cube|2DRect|1DArray|2DArray|CubeArray|)Shadow sampler3DRect shared short sizeof smooth static struct \
subroutine superp switch template texture this true typedef uint uniform union unsigned using varying void volatile \
VULKAN while writeonly";
/// The functions of GLSL's library. A program cannot have one with the same parameters, whether it uses them or not.
const FUNCTIONS_OF_GLSL: &str = "radians degrees (a|)(sin|cos|tan)(h|) pow (exp|log)(2|) (inverse|)sqrt abs sign \
floor trunc round roundEven ceil fract mod modf min max clamp mix step smoothstep isnan isinf floatBitsTo(Int|Uint) \
(int|uint)BitsToFloat fma frexp ldexp (pack|unpack)(Unorm|Snorm|Half|Double|Float|Int|Uint)(2x16|4x8|2x32|4x16|2x8) \
(pack|unpack)(8|16|32|64) length distance dot cross normalize ftransform faceforward reflect refract matrixCompMult \
outerProduct transpose determinant inverse (lessThan|greaterThan)(Equal|) equal notEqual any all not uaddCarry \
usubBorrow (u|i)mulExtended bitfield(Extract|Insert|Reverse) bitCount find(LSB|MSB) \
texture(Proj|)(Lod|Grad|)(Offset|) textureGather(Offset|Offsets|) texture(Size|QueryLod|QueryLevels|Samples) \
texelFetch(Offset|) image(Size|Samples|Load|Store) imageAtomic* atomic* dFd(x|y)(Fine|Coarse|) fwidth(Fine|Coarse|) \
interpolateAt(Centroid|Sample|Offset) noise(1|2|3|4) (Emit|EmitStream)Vertex (End|EndStream)Primitive \
(group|)(memory|Memory)Barrier* barrier controlBarrier subpassLoad subgroup* anyInvocation allInvocations(Equal|)";
/// The types and macros of Metal's library, in addition to the words of the language.
const METAL: &str = "\
(bool|char|uchar|short|ushort|int|uint|long|ulong|half|float|double|bfloat)(2|3|4|8|16|)(x2|x3|x4|) \
(int|uint)(8|16|32|64)(_t|) (size|ptrdiff|intptr|uintptr)_t METAL_* MTL(Quad|Triangle)TessellationFactorsHalf \
(CHAR|SCHAR|UCHAR|SHRT|USHRT|INT|UINT|LONG|ULONG)_(BIT|MAX|MIN) \
(FLT|HALF|BFLT|DBL)_(MAX|MIN|EPSILON|RADIX|DIG|MANT_DIG|DECIMAL_DIG|MAX_EXP|MIN_EXP|MAX_10_EXP|MIN_10_EXP) \
M_(E|LOG2E|LOG10E|LN2|LN10|PI|PI_2|PI_4|1_PI|2_PI|2_SQRTPI|SQRT2|SQRT1_2)_(F|H|BF) HUGE_VAL(F|H|BF) INFINITY NAN \
MAX(FLOAT|HALF|BFLOAT) FP_ILOGB(0|NAN) as_type assert coherent complex quad simd is_function_constant_defined";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_count_up_and_avoid_reserved_ones() {
        let mut n = Namer::default();
        n.reserve("a_1");
        assert_eq!(&*n.fresh("a"), "a_0");
        assert_eq!(&*n.fresh("a"), "a_2");
        assert_eq!(&*n.fresh("a_1"), "a_1_0");
        assert_eq!(&*n.temp(), "_S1");
        assert_eq!(&*n.fresh(""), "_S2");
    }

    #[test]
    fn a_function_leaves_the_names_of_the_library_where_calls_would_mean_those() {
        for name in ["length", "WaveMatch", "tex2Dlod", "ObjectToWorld3x4"] {
            assert!(is_usable(Lang::Hlsl, name));
            assert!(!is_usable_for_function(Lang::Hlsl, name));
            assert!(is_usable_for_function(Lang::Metal, name));
            assert!(is_usable_for_function(Lang::Wgsl, name));
        }
        assert!(is_usable_for_function(Lang::Hlsl, "WaveHeight"));
        assert!(!is_usable_for_function(Lang::Glsl, "length"));
        // A constant of naga.
        assert!(!is_usable(Lang::Wgsl, "RAY_FLAG_NONE"));
    }

    #[test]
    fn any_text_becomes_an_identifier() {
        assert_eq!(&*scrub("List<int>"), "Listx3Cintx3E");
        assert_eq!(&*scrub("a__b_"), "a_b");
        assert_eq!(&*scrub("scene.mats.base"), "scene_mats_base");
        assert_eq!(&*scrub("2d"), "_2d");
        assert_eq!(&*scrub("gl_Position"), "x_gl_Position");
        assert_eq!(&*scrub("é"), "xE9");
        assert_eq!(scrub(&"a".repeat(2000)).len(), LONGEST);
    }
}
