// The names that GLSL has for types, and what its types can do more than those of the core library.

#define VECTORS_OF(PREFIX, T) \
    typealias PREFIX##vec2 = vector<T, 2>; \
    typealias PREFIX##vec3 = vector<T, 3>; \
    typealias PREFIX##vec4 = vector<T, 4>;

typealias vec2 = vector<float, 2>;
typealias vec3 = vector<float, 3>;
typealias vec4 = vector<float, 4>;
VECTORS_OF(d, double)
VECTORS_OF(b, bool)
VECTORS_OF(i, int)
VECTORS_OF(u, uint)
VECTORS_OF(f16, half)
VECTORS_OF(i8, int8_t)
VECTORS_OF(u8, uint8_t)
VECTORS_OF(i16, int16_t)
VECTORS_OF(u16, uint16_t)
VECTORS_OF(i64, int64_t)
VECTORS_OF(u64, uint64_t)

// A matrix of GLSL is a list of columns and one of Slang a list of rows. The columns of the one are the rows of the other, so `m[i]` and the order of the numbers mean the same.
// The operator `*` and the functions for matrices therefore take their operands the other way round.
#define MATRICES_OF(NAME, T) \
    typealias NAME##2x2 = matrix<T, 2, 2>; \
    typealias NAME##2x3 = matrix<T, 2, 3>; \
    typealias NAME##2x4 = matrix<T, 2, 4>; \
    typealias NAME##3x2 = matrix<T, 3, 2>; \
    typealias NAME##3x3 = matrix<T, 3, 3>; \
    typealias NAME##3x4 = matrix<T, 3, 4>; \
    typealias NAME##4x2 = matrix<T, 4, 2>; \
    typealias NAME##4x3 = matrix<T, 4, 3>; \
    typealias NAME##4x4 = matrix<T, 4, 4>; \
    typealias NAME##2 = matrix<T, 2, 2>; \
    typealias NAME##3 = matrix<T, 3, 3>; \
    typealias NAME##4 = matrix<T, 4, 4>;

MATRICES_OF(mat, float)
MATRICES_OF(dmat, double)
MATRICES_OF(f16mat, half)

// A longer vector makes a shorter one.
extension<T> vector<T, 2>
{
    __init(vector<T, 3> bigger) { this = bigger.xy; }
    __init(vector<T, 4> bigger) { this = bigger.xy; }
}
extension<T> vector<T, 3>
{
    __init(vector<T, 4> bigger) { this = bigger.xyz; }
}

extension<T, let N : int> Array<T, N>
{
    int length() { return N; }
}

// The products of linear algebra. The checker comes here only with operands that go together.
#define FLOAT __BuiltinFloatingPointType
[ForceInline]
matrix<T, R, L> operator*<T : FLOAT, let L : int, let C : int, let R : int>(matrix<T, C, L> left, matrix<T, R, C> right) { return mul(right, left); }
[ForceInline]
vector<T, R> operator*<T : FLOAT, let C : int, let R : int>(vector<T, C> left, matrix<T, R, C> right) { return mul(right, left); }
[ForceInline]
vector<T, C> operator*<T : FLOAT, let C : int, let R : int>(matrix<T, R, C> left, vector<T, R> right) { return mul(right, left); }

// Vectors are equal as a whole. An integer is also a logical type, so the first two win for it.
#define EQUAL(RANK, CLASS) \
    [ForceInline] [OverloadRank(RANK)] bool operator==<T : CLASS, let N : int>(vector<T, N> left, vector<T, N> right) { return all(equal(left, right)); } \
    [ForceInline] [OverloadRank(RANK)] bool operator!=<T : CLASS, let N : int>(vector<T, N> left, vector<T, N> right) { return any(notEqual(left, right)); }

EQUAL(1, __BuiltinArithmeticType)
EQUAL(0, __BuiltinLogicalType)

// Textures that bring their sampler.

#define SAMPLERS(NAME, TYPE) \
    typealias sampler##NAME = TYPE<float4>; \
    typealias isampler##NAME = TYPE<int4>; \
    typealias usampler##NAME = TYPE<uint4>;

SAMPLERS(1D, Sampler1D)
SAMPLERS(2D, Sampler2D)
SAMPLERS(3D, Sampler3D)
SAMPLERS(Cube, SamplerCube)
SAMPLERS(1DArray, Sampler1DArray)
SAMPLERS(2DArray, Sampler2DArray)
SAMPLERS(CubeArray, SamplerCubeArray)
SAMPLERS(2DMS, Sampler2DMS)
SAMPLERS(2DMSArray, Sampler2DMSArray)
SAMPLERS(2DRect, Sampler2DRect)
SAMPLERS(Buffer, SamplerBuffer)

typealias sampler1DShadow = Sampler1DShadow;
typealias sampler2DShadow = Sampler2DShadow;
typealias samplerCubeShadow = SamplerCubeShadow;
typealias sampler1DArrayShadow = Sampler1DArrayShadow;
typealias sampler2DArrayShadow = Sampler2DArrayShadow;
typealias samplerCubeArrayShadow = SamplerCubeArrayShadow;

// A texture with places in texels was one of its own in earlier hardware.
typealias Sampler2DRect<T : ITexelElement = float4, let sampleCount : int = 0, let format : int = 0> = _Texture<T, __Shape2D, 0, 0, sampleCount, 0, 0, 1, format>;
typealias sampler2DRectShadow<let sampleCount : int = 0, let format : int = 0> = _Texture<float, __Shape2D, 0, 0, sampleCount, 0, 1, 1, format>;
typealias SamplerBuffer<T : ITexelElement, let format : int = 0> = _Texture<T, __ShapeBuffer, 0, 0, 0, 1, 0, 0, format>;

// Textures that shaders write. The type says what one component is, although four of them are read and written.

#define IMAGE(NAME, T, SHAPE, ARRAY, MULTISAMPLE) \
    typealias NAME<let format : int = 0> = _Texture<T, SHAPE, ARRAY, MULTISAMPLE, 0, 1, 0, 0, format>;
#define IMAGES_OF(PREFIX, T) \
    IMAGE(PREFIX##1D, T, __Shape1D, 0, 0) \
    IMAGE(PREFIX##2D, T, __Shape2D, 0, 0) \
    IMAGE(PREFIX##3D, T, __Shape3D, 0, 0) \
    IMAGE(PREFIX##Cube, T, __ShapeCube, 0, 0) \
    IMAGE(PREFIX##2DRect, T, __Shape2D, 0, 0) \
    IMAGE(PREFIX##1DArray, T, __Shape1D, 1, 0) \
    IMAGE(PREFIX##2DArray, T, __Shape2D, 1, 0) \
    IMAGE(PREFIX##CubeArray, T, __ShapeCube, 1, 0) \
    IMAGE(PREFIX##Buffer, T, __ShapeBuffer, 0, 0) \
    IMAGE(PREFIX##2DMS, T, __Shape2D, 0, 1) \
    IMAGE(PREFIX##2DMSArray, T, __Shape2D, 1, 1)

IMAGES_OF(image, float)
IMAGES_OF(iimage, int)
IMAGES_OF(uimage, uint)
IMAGES_OF(i64image, int64_t)
IMAGES_OF(u64image, uint64_t)

// What an earlier subpass has written for the same pixel.
#define SUBPASS_INPUT(NAME, T) \
    [require(glsl_spirv, subpass)] typealias NAME = __SubpassImpl<T, 0>; \
    [require(glsl_spirv, subpass)] typealias NAME##MS = __SubpassImpl<T, 1>;

SUBPASS_INPUT(subpassInput, vec4)
SUBPASS_INPUT(isubpassInput, ivec4)
SUBPASS_INPUT(usubpassInput, uvec4)

[require(glsl_hlsl_metal_spirv, subpass)] [__op("subpass_load")] T subpassLoad<T>(__SubpassImpl<T, 0> subpass);
[require(glsl_hlsl_metal_spirv, subpass)] [__op("subpass_load")] T subpassLoad<T>(__SubpassImpl<T, 1> subpass, int sample);
