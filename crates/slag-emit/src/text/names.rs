//! Names of the output.
//!
//! A name is its spelling in the source, an underscore and a number: `color_0`, `color_1`.
//! No language has a reserved word of that form, so only the names of entry points, which stay as they are, can clash with one.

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
        self.temps += 1;
        text!("_S{}", self.temps)
    }
}

/// The most letters of a name that are kept. Compilers of GLSL refuse names of more than 1024.
const LONGEST: usize = 255;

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

/// Whether a name can stand in the output as it is.
pub fn is_usable(lang: Lang, name: &str) -> bool {
    let starts = name.bytes().next().is_some_and(|b| !b.is_ascii_digit());
    // Only the generated names of built-in things start like this.
    starts && !name.starts_with("gl_") && !is_reserved(lang, name)
}

/// Whether an entry point cannot keep this name.
pub fn is_reserved(lang: Lang, name: &str) -> bool {
    let words = match lang {
        Lang::Metal => METAL,
        Lang::Wgsl => WGSL,
        Lang::Hlsl | Lang::Dxil => HLSL,
        _ => GLSL,
    };
    words.split_ascii_whitespace().any(|w| w == name)
        || lang == Lang::Metal && CPP.split_ascii_whitespace().any(|w| w == name)
        || name.contains("__")
        || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

const CPP: &str = "alignas alignof and and_eq asm auto bitand bitor bool break case catch char char16_t char32_t class compl \
const const_cast constexpr continue decltype default delete do double dynamic_cast else enum explicit export extern false \
float for friend goto if inline int long mutable namespace new noexcept not not_eq nullptr operator or or_eq private \
protected public register reinterpret_cast return short signed sizeof static static_assert static_cast struct switch \
template this thread_local throw true try typedef typeid typename union unsigned using virtual void volatile wchar_t while \
xor xor_eq";
const METAL: &str = "main vertex fragment kernel device constant thread threadgroup threadgroup_imageblock ray_data \
object_data visible intersection stitchable mesh object half uint ulong ushort uchar metal sampler texture array vec \
matrix atomic_int atomic_uint atomic_bool discard_fragment";
const WGSL: &str = "alias break case const const_assert continue continuing default diagnostic discard else enable false \
fn for if let loop override requires return struct switch true var while NULL Self abstract active alignas alignof as asm \
async attribute auto await become cast catch class co_await co_return co_yield coherent column_major common compile \
constexpr const_cast consteval constinit crate debugger decltype delete demote dynamic_cast enum explicit export extends \
extern external fallthrough filter final finally friend from fxgroup get goto groupshared highp impl implements import \
inline instanceof interface layout lowp macro match mediump meta mod module move mut mutable namespace new nil noexcept \
noinline nointerpolation non_coherent noncoherent noperspective null nullptr of operator package packoffset pass patch \
pixelfragment precise precision premerge priv protected pub public readonly ref regardless register reinterpret_cast \
resource restrict self set shared sizeof smooth snorm static static_assert static_cast std subroutine super target \
template this thread_local throw trait try type typedef typeid typename typeof union unless unorm unsafe unsized use using \
varying virtual volatile wgsl where with writeonly yield";
const HLSL: &str = "AppendStructuredBuffer BlendState Buffer ByteAddressBuffer ComputeShader ConsumeStructuredBuffer \
DepthStencilState DepthStencilView DomainShader GeometryShader Hullshader InputPatch LineStream OutputPatch PixelShader \
PointStream RasterizerState RenderTargetView SamplerComparisonState SamplerState StructuredBuffer Texture1D Texture2D \
Texture3D TextureCube TriangleStream VertexShader asm asm_fragment bool break case cbuffer centroid class column_major \
compile compile_fragment const continue default discard do double dword else export extern false float for fxgroup \
globallycoherent groupshared half if in inline inout int interface line lineadj linear matrix min10float min12int \
min16float min16int min16uint namespace nointerpolation noperspective null operator out packoffset pass pixelfragment \
point precise register return row_major sample sampler shared snorm stateblock stateblock_state static string struct \
switch tbuffer technique technique10 technique11 texture triangle triangleadj true typedef uint uniform unorm unsigned \
vector vertexfragment void volatile while";
// `main` is not here, because every entry point of GLSL has this name.
const GLSL: &str = "active asm atomic_uint attribute bool break buffer bvec2 bvec3 bvec4 case cast centroid class coherent \
common const continue default discard dmat2 dmat3 dmat4 do double dvec2 dvec3 dvec4 else enum extern external false filter \
fixed flat float for fvec2 fvec3 fvec4 goto half highp hvec2 hvec3 hvec4 if image1D image2D image3D imageBuffer \
imageCube in inline inout input int interface invariant isampler2D iimage2D ivec2 ivec3 ivec4 layout long lowp mat2 mat3 \
mat4 mediump namespace noinline noperspective out output partition patch precise precision public readonly resource \
restrict return sample sampler sampler1D sampler2D sampler3D samplerBuffer samplerCube samplerShadow shared short sizeof \
smooth static struct subroutine superp switch template texture texture1D texture2D texture3D textureBuffer textureCube \
this true typedef uimage2D uint uniform union unsigned usampler2D using uvec2 uvec3 uvec4 varying vec2 vec3 vec4 void \
volatile while writeonly";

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
