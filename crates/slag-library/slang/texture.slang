// Textures and samplers.

[sealed] interface __ITextureShape
{
    static const int flavor;
    // Components of a coordinate, and of an offset in it.
    static const int dimensions;
    static const int planeDimensions;
}
[sealed] interface __ITextureShape1D2D3D : __ITextureShape {}

#define SHAPE(NAME, MAGIC, BASE, FLAVOR, COORDINATE, OFFSET) \
    [__magic(MAGIC)] \
    struct NAME : BASE \
    { \
        static const int flavor = FLAVOR; \
        static const int dimensions = COORDINATE; \
        static const int planeDimensions = OFFSET; \
    }

SHAPE(__Shape1D, "shape 1d", __ITextureShape1D2D3D, 1, 1, 1)
SHAPE(__Shape2D, "shape 2d", __ITextureShape1D2D3D, 2, 2, 2)
SHAPE(__Shape3D, "shape 3d", __ITextureShape1D2D3D, 3, 3, 3)
SHAPE(__ShapeCube, "shape cube", __ITextureShape, 4, 3, 2)
[require(cpp_glsl_hlsl_metal_spirv)] SHAPE(__ShapeBuffer, "shape buffer", __ITextureShape, 5, 1, 1)

[sealed] interface ITexelElement
{
    associatedtype Element : __BuiltinArithmeticType;
    static const int elementCount;
    [OverloadRank(-1)] __init(Element x);
}

extension<T : __BuiltinArithmeticType> T : ITexelElement
{
    typealias Element = T;
    static const int elementCount = 1;
    [__op("cast")] __init(Element x);
}

#define TEXEL_VECTOR(T) \
    extension<let N : int> vector<T, N> : ITexelElement \
    { \
        typealias Element = T; \
        static const int elementCount = N; \
        [OverloadRank(-1)] [__op("splat")] __init(Element x); \
    }

TEXEL_VECTOR(half)
TEXEL_VECTOR(float)
TEXEL_VECTOR(int8_t)
TEXEL_VECTOR(int16_t)
TEXEL_VECTOR(int)
TEXEL_VECTOR(uint8_t)
TEXEL_VECTOR(uint16_t)
TEXEL_VECTOR(uint)

// Texels have at most 16 bytes, so there are only two of these numbers.
#define TEXEL_PAIR(T) \
    extension vector<T, 2> : ITexelElement \
    { \
        typealias Element = T; \
        static const int elementCount = 2; \
        [OverloadRank(-1)] [__op("splat")] __init(Element x); \
    }

TEXEL_PAIR(double)
TEXEL_PAIR(uint64_t)
TEXEL_PAIR(int64_t)

[__magic("sampler")]
struct SamplerState {}

[__magic("sampler compare")]
struct SamplerComparisonState {}

// `access` is 0 for reading, 1 for reading and writing, 2 for writing, 3 for writing in the order of the primitives, and 4 for feedback.
[__magic("texture")]
struct _Texture<T : ITexelElement, Shape : __ITextureShape, let isArray : int, let isMS : int, let sampleCount : int, let access : int, let isShadow : int, let isCombined : int, let format : int>
{
}

[__op("tex_size")] S __textureSize<S, X>(X texture);
[__op("tex_size")] S __textureSize<S, X>(X texture, uint level);
[__op("tex_levels")] uint __textureLevels<X>(X texture);
[__op("tex_samples")] uint __textureSamples<X>(X texture);
[__op("tex_load")] T __textureLoad<T, X, C>(X texture, C location, int level);
[__op("tex_load.offset")] T __textureLoad<T, X, C, O>(X texture, C location, int level, O offset);
[__op("tex_load.offset.status")] T __textureLoad<T, X, C, O>(X texture, C location, int level, O offset, out uint status);

[require(hlsl_spirv, sm_5_0)] [__op("resident")] bool CheckAccessFullyMapped(uint status);

#define LOCATION vector<float, Shape.dimensions + isArray>
#define SLOPE vector<float, Shape.dimensions>
#define OFFSET constexpr vector<int, Shape.planeDimensions>

// Sampling. A combined texture brings its own sampler, so there the first parameter is missing.
// `STATE` and `COMPARISON` are macros without parameters that give the parameter with its comma, or nothing.
// They are called as late as possible, because their comma would otherwise separate arguments of other macros.

#define NOTHING()
#define WITH_SAMPLER() SamplerState s,
#define WITH_COMPARISON() SamplerComparisonState s,

#define ALL cpp_cuda_glsl_hlsl_metal_spirv_wgsl
#define NOT_CUDA cpp_glsl_hlsl_metal_spirv_wgsl
#define NOT_CPU glsl_hlsl_metal_spirv_wgsl

// The versions with a limit of the level need something else for a combined texture: `CLAMP`, `NEEDS_GRAD` and `NEEDS_GRAD_CLAMP`.
#define SAMPLE_METHODS(STATE, COMPARISON, CLAMP, NEEDS_GRAD, NEEDS_GRAD_CLAMP) \
    [require(ALL, texture_sm_4_0_fragment)] [__op("tex_sample")] T Sample(STATE() LOCATION location); \
    [require(NOT_CUDA, texture_sm_4_0_fragment)] [__op("tex_sample.offset")] T Sample(STATE() LOCATION location, OFFSET offset); \
    [require(cpp_glsl_hlsl_metal_spirv, CLAMP)] [__op("tex_sample.offset.min")] T Sample(STATE() LOCATION location, OFFSET offset, float clamp); \
    [require(hlsl_spirv)] [require(cpp_glsl, CLAMP)] [require(metal, CLAMP)] [__op("tex_sample.offset.min.status")] T Sample(STATE() LOCATION location, OFFSET offset, float clamp, out uint status); \
    [require(NOT_CUDA, texture_sm_4_0_fragment)] [__op("tex_sample.bias")] T SampleBias(STATE() LOCATION location, float bias); \
    [require(NOT_CUDA, texture_sm_4_0_fragment)] [__op("tex_sample.bias.offset")] T SampleBias(STATE() LOCATION location, float bias, OFFSET offset); \
    [require(hlsl_spirv, sm_5_0)] [__op("tex_sample.bias.offset.min.status")] T SampleBias(STATE() LOCATION location, float bias, OFFSET offset, float clamp, out uint status); \
    [require(ALL, texture_sm_4_0)] [__op("tex_sample.level")] T SampleLevel(STATE() LOCATION location, float level); \
    [require(NOT_CUDA, texture_sm_4_0)] [__op("tex_sample.level.offset")] T SampleLevel(STATE() LOCATION location, float level, OFFSET offset); \
    [require(hlsl_spirv, sm_5_0)] [__op("tex_sample.level.offset.status")] T SampleLevel(STATE() LOCATION location, float level, OFFSET offset, out uint status); \
    NEEDS_GRAD [__op("tex_sample.grad")] T SampleGrad(STATE() LOCATION location, SLOPE gradX, SLOPE gradY); \
    [require(NOT_CUDA, texture_sm_4_0)] [__op("tex_sample.grad.offset")] T SampleGrad(STATE() LOCATION location, SLOPE gradX, SLOPE gradY, constexpr vector<int, Shape.dimensions> offset); \
    NEEDS_GRAD_CLAMP [__op("tex_sample.grad.offset.min")] T SampleGrad(STATE() LOCATION location, SLOPE gradX, SLOPE gradY, constexpr vector<int, Shape.dimensions> offset, float lodClamp); \
    [require(hlsl_spirv, sm_5_0)] [__op("tex_sample.grad.offset.min.status")] T SampleGrad(STATE() LOCATION location, SLOPE gradX, SLOPE gradY, constexpr vector<int, Shape.dimensions> offset, float lodClamp, out uint status); \
    [require(NOT_CPU, texture_shadow)] [__op("tex_sample.compare")] float SampleCmp(COMPARISON() LOCATION location, float compareValue); \
    [require(NOT_CPU, texture_shadow)] [__op("tex_sample.compare.offset")] float SampleCmp(COMPARISON() LOCATION location, float compareValue, OFFSET offset); \
    [require(hlsl_spirv, sm_5_0)] [__op("tex_sample.compare.offset.min.status")] float SampleCmp(COMPARISON() LOCATION location, float compareValue, OFFSET offset, float clamp, out uint status); \
    [require(NOT_CPU, texture_shadow)] [__op("tex_sample.compare.zero")] float SampleCmpLevelZero(COMPARISON() LOCATION location, float compareValue); \
    [require(NOT_CPU, texture_shadow)] [__op("tex_sample.compare.zero.offset")] float SampleCmpLevelZero(COMPARISON() LOCATION location, float compareValue, OFFSET offset); \
    [require(hlsl_spirv, sm_5_0)] [__op("tex_sample.compare.zero.offset.status")] float SampleCmpLevelZero(COMPARISON() LOCATION location, float compareValue, OFFSET offset, out uint status); \
    [require(glsl_hlsl_metal_spirv, texture_shadowlod)] [__op("tex_sample.compare.level")] float SampleCmpLevel(COMPARISON() LOCATION location, float compareValue, float level); \
    [require(glsl_hlsl_metal_spirv, texture_shadowlod)] [__op("tex_sample.compare.level.offset")] float SampleCmpLevel(COMPARISON() LOCATION location, float compareValue, float level, OFFSET offset); \
    [require(hlsl_spirv, texture_shadowlod)] [__op("tex_sample.compare.level.offset.status")] float SampleCmpLevel(COMPARISON() LOCATION location, float compareValue, float level, OFFSET offset, out uint status); \
    [require(glsl_hlsl_spirv, texture_shadowgrad)] [__op("tex_sample.compare.grad")] float SampleCmpGrad(COMPARISON() LOCATION location, float compareValue, SLOPE gradX, SLOPE gradY); \
    [require(glsl_hlsl_spirv, texture_shadowgrad)] [__op("tex_sample.compare.grad.offset")] float SampleCmpGrad(COMPARISON() LOCATION location, float compareValue, SLOPE gradX, SLOPE gradY, OFFSET offset); \
    [require(hlsl_spirv, texture_shadowgrad)] [__op("tex_sample.compare.grad.offset.status")] float SampleCmpGrad(COMPARISON() LOCATION location, float compareValue, SLOPE gradX, SLOPE gradY, OFFSET offset, out uint status); \
    [require(glsl_hlsl_spirv, texture_shadowbias)] [__op("tex_sample.compare.bias")] float SampleCmpBias(COMPARISON() LOCATION location, float compareValue, float bias); \
    [require(glsl_hlsl_spirv, texture_shadowbias)] [__op("tex_sample.compare.bias.offset")] float SampleCmpBias(COMPARISON() LOCATION location, float compareValue, float bias, OFFSET offset); \
    [require(hlsl_spirv, texture_shadowbias)] [__op("tex_sample.compare.bias.offset.status")] float SampleCmpBias(COMPARISON() LOCATION location, float compareValue, float bias, OFFSET offset, out uint status);

extension<T : ITexelElement, Shape : __ITextureShape, let isArray : int, let isMS : int, let sampleCount : int, let isShadow : int, let format : int> _Texture<T, Shape, isArray, isMS, sampleCount, 0, isShadow, 0, format>
{
    SAMPLE_METHODS(WITH_SAMPLER, WITH_COMPARISON, texture_sm_4_0_fragment, [require(NOT_CUDA, texture_sm_4_0)], [require(cpp_glsl_hlsl_metal_spirv, texture_sm_4_0)])
}

extension<T : ITexelElement, Shape : __ITextureShape, let isArray : int, let isMS : int, let sampleCount : int, let isShadow : int, let format : int> _Texture<T, Shape, isArray, isMS, sampleCount, 0, isShadow, 1, format>
{
    SAMPLE_METHODS(NOTHING, NOTHING, texture_sm_4_1_clamp_fragment, [require(ALL, texture_sm_4_0)], [require(cpp_glsl_hlsl_metal_spirv, texture_sm_4_1_clamp_fragment)])
    [require(ALL, texture_sm_4_0)] [__op("tex_sample.zero")] T SampleLevelZero(LOCATION location);
    [require(NOT_CUDA, texture_sm_4_0)] [__op("tex_sample.zero.offset")] T SampleLevelZero(LOCATION location, OFFSET offset);
    [require(hlsl_spirv, sm_5_0)] [__op("tex_sample.zero.offset.status")] T SampleLevelZero(LOCATION location, OFFSET offset, out uint status);
    [require(glsl_hlsl_metal_spirv, texture_querylod)] [__op("tex_lod.0")] float CalculateLevelOfDetail(SLOPE location);
    [require(glsl_hlsl_metal_spirv, texture_querylod)] [__op("tex_lod.1")] float CalculateLevelOfDetailUnclamped(SLOPE location);
}

extension<T : ITexelElement, Shape : __ITextureShape, let isArray : int, let isMS : int, let sampleCount : int, let access : int, let isShadow : int, let format : int> _Texture<T, Shape, isArray, isMS, sampleCount, access, isShadow, 0, format>
{
    [require(glsl_hlsl_metal_spirv, texture_querylod)] [__op("tex_lod.0")] float CalculateLevelOfDetail(SamplerState s, SLOPE location);
    [require(glsl_hlsl_metal_spirv, texture_querylod)] [__op("tex_lod.1")] float CalculateLevelOfDetailUnclamped(SamplerState s, SLOPE location);
    [require(glsl_hlsl_metal_spirv, texture_querylod)] [__op("tex_lod.0")] float CalculateLevelOfDetail(SamplerComparisonState s, SLOPE location);
    [require(glsl_hlsl_metal_spirv, texture_querylod)] [__op("tex_lod.1")] float CalculateLevelOfDetailUnclamped(SamplerComparisonState s, SLOPE location);
}

// Gathering one component of four texels.

#define FOUR vector<T.Element, 4>
#define WITH_REFERENCE() , T.Element compareValue
#define GATHER(NAME, STATE, COMPARED, OP, TARGETS) \
    [require(TARGETS, texture_gather)] [__op(OP)] FOUR NAME(STATE() LOCATION location COMPARED()); \
    [require(hlsl, texture_gather)] [__op(OP ".status")] FOUR NAME(STATE() LOCATION location COMPARED(), out uint status); \
    [require(NOT_CPU, texture_gather)] [__op(OP ".offset")] FOUR NAME(STATE() LOCATION location COMPARED(), vector<int, Shape.planeDimensions> offset); \
    [require(hlsl, texture_gather)] [__op(OP ".offset.status")] FOUR NAME(STATE() LOCATION location COMPARED(), OFFSET offset, out uint status); \
    [require(NOT_CPU, texture_gather)] [__op(OP ".offsets")] FOUR NAME(STATE() LOCATION location COMPARED(), OFFSET offset1, OFFSET offset2, OFFSET offset3, OFFSET offset4); \
    [require(hlsl, texture_gather)] [__op(OP ".offsets.status")] FOUR NAME(STATE() LOCATION location COMPARED(), OFFSET offset1, OFFSET offset2, OFFSET offset3, OFFSET offset4, out uint status);
#define GATHER_METHODS(STATE, COMPARISON) \
    GATHER(Gather, STATE, NOTHING, "tex_gather.red", cuda_glsl_hlsl_metal_spirv_wgsl) \
    GATHER(GatherRed, STATE, NOTHING, "tex_gather.red", cuda_glsl_hlsl_metal_spirv_wgsl) \
    GATHER(GatherGreen, STATE, NOTHING, "tex_gather.green", cuda_glsl_hlsl_metal_spirv_wgsl) \
    GATHER(GatherBlue, STATE, NOTHING, "tex_gather.blue", cuda_glsl_hlsl_metal_spirv_wgsl) \
    GATHER(GatherAlpha, STATE, NOTHING, "tex_gather.alpha", cuda_glsl_hlsl_metal_spirv_wgsl) \
    GATHER(GatherCmp, COMPARISON, WITH_REFERENCE, "tex_gather.compare.red", NOT_CPU) \
    GATHER(GatherCmpRed, COMPARISON, WITH_REFERENCE, "tex_gather.compare.red", NOT_CPU) \
    GATHER(GatherCmpGreen, COMPARISON, WITH_REFERENCE, "tex_gather.compare.green", NOT_CPU) \
    GATHER(GatherCmpBlue, COMPARISON, WITH_REFERENCE, "tex_gather.compare.blue", NOT_CPU) \
    GATHER(GatherCmpAlpha, COMPARISON, WITH_REFERENCE, "tex_gather.compare.alpha", NOT_CPU)

extension<T : ITexelElement, Shape : __ITextureShape, let isArray : int, let sampleCount : int, let isShadow : int, let format : int> _Texture<T, Shape, isArray, 0, sampleCount, 0, isShadow, 0, format>
{
    GATHER_METHODS(WITH_SAMPLER, WITH_COMPARISON)
}
extension<T : ITexelElement, Shape : __ITextureShape, let isArray : int, let sampleCount : int, let isShadow : int, let format : int> _Texture<T, Shape, isArray, 0, sampleCount, 0, isShadow, 1, format>
{
    GATHER_METHODS(NOTHING, NOTHING)
}

// Reading single texels. The last component of a location is the level, so these depend on the number of components.

#define ANY_TEXTURE(SHAPE, ARRAY, MULTISAMPLE, ACCESS) \
    extension<T : ITexelElement, let sampleCount : int, let isShadow : int, let isCombined : int, let format : int> _Texture<T, SHAPE, ARRAY, MULTISAMPLE, sampleCount, ACCESS, isShadow, isCombined, format>

#define LOADS(SHAPE, ARRAY, COMPONENTS, LAST, PLACE, LEVEL, AXES) \
    ANY_TEXTURE(SHAPE, ARRAY, 0, 0) \
    { \
        [require(ALL, texture_sm_4_1)] T Load(vector<int, LAST> location) { return __textureLoad<T>(this, location.PLACE, location.LEVEL); } \
        [require(ALL, texture_sm_4_1)] T Load(vector<int, LAST> location, constexpr vector<int, AXES> offset) { return __textureLoad<T>(this, location.PLACE, location.LEVEL, offset); } \
        [require(hlsl_spirv, texture_sm_4_1_samplerless)] T Load(vector<int, LAST> location, constexpr vector<int, AXES> offset, out uint status) { return __textureLoad<T>(this, location.PLACE, location.LEVEL, offset, status); } \
        __subscript(vector<uint, COMPONENTS> location) -> T { [require(ALL, texture_sm_4_1)] get { return __textureLoad<T>(this, location, 0); } } \
    }
#define MULTISAMPLE_LOADS(ARRAY, COMPONENTS, LAST, PLACE, SAMPLE) \
    ANY_TEXTURE(__Shape2D, ARRAY, 1, 0) \
    { \
        [require(NOT_CPU, texture_sm_4_1)] [__op("tex_load")] T Load(vector<int, COMPONENTS> location, int sampleIndex); \
        [require(glsl_hlsl_spirv_wgsl, texture_sm_4_1)] T Load(vector<int, LAST> locationAndSampleIndex) { return this.Load(locationAndSampleIndex.PLACE, locationAndSampleIndex.SAMPLE); } \
        [require(NOT_CPU, texture_sm_4_1)] [__op("tex_load.offset")] T Load(vector<int, COMPONENTS> location, int sampleIndex, constexpr int2 offset); \
        [require(hlsl_spirv, texture_sm_4_1_samplerless)] [__op("tex_load.offset.status")] T Load(vector<int, COMPONENTS> location, int sampleIndex, constexpr int2 offset, out uint status); \
        __subscript(vector<uint, COMPONENTS> location) -> T { [require(NOT_CPU, texture_sm_4_1)] get { return __textureLoad<T>(this, location, 0); } } \
        __subscript(vector<uint, COMPONENTS> location, int sampleIndex) -> T { [require(NOT_CPU, texture_sm_4_1)] [__op("tex_load")] get; } \
    }

LOADS(__Shape1D, 0, 1, 2, x, y, 1)
LOADS(__Shape1D, 1, 2, 3, xy, z, 1)
LOADS(__Shape2D, 0, 2, 3, xy, z, 2)
LOADS(__Shape2D, 1, 3, 4, xyz, w, 2)
LOADS(__Shape3D, 0, 3, 4, xyz, w, 3)
// The third component is the side. Only Metal has these, and a pass says so for the other targets.
LOADS(__ShapeCube, 0, 3, 4, xyz, w, 2)
MULTISAMPLE_LOADS(0, 2, 3, xy, z)
MULTISAMPLE_LOADS(1, 3, 4, xyz, w)

#define TEXEL vector<int, Shape.dimensions + isArray>
#define UNSIGNED_TEXEL vector<uint, Shape.dimensions + isArray>
#define STORAGE_TEXTURE(MULTISAMPLE, ACCESS) \
    extension<T : ITexelElement, Shape : __ITextureShape, let isArray : int, let sampleCount : int, let isShadow : int, let format : int> _Texture<T, Shape, isArray, MULTISAMPLE, sampleCount, ACCESS, isShadow, 0, format>
// `GLSL` is what it takes to read and write in GLSL.
#define IMAGE GL_ARB_shader_image_load_store
#define ORDERED_IMAGE GL_ARB_shader_image_load_store, GL_ARB_fragment_shader_interlock
#define STORAGE_LOADS(GLSL) \
    [require(cpp_cuda_hlsl_metal_spirv_wgsl, texture_sm_4_1)] [require(glsl, GLSL)] [__op("tex_load")] T Load(TEXEL location); \
    [require(hlsl_spirv, texture_sm_4_1)] [__op("tex_load.status")] T Load(TEXEL location, out uint status); \
    [require(cpp_hlsl_spirv, texture_sm_4_1)] [require(glsl, GLSL)] T Load(TEXEL location, TEXEL offset) { return this.Load(location + offset); } \
    [require(cpp_hlsl)] [require(spirv, texture_sm_4_1)] [require(glsl, GLSL)] T Load(TEXEL location, TEXEL offset, out uint status) { return this.Load(location + offset, status); }
#define STORE(GLSL) \
    [require(cpp_cuda_hlsl_metal_spirv_wgsl)] [require(glsl, GLSL)] [__op("tex_store")] void Store(UNSIGNED_TEXEL location, T newValue);

STORAGE_TEXTURE(0, 1)
{
    STORAGE_LOADS(IMAGE)
    STORE(IMAGE)
    [require(cpp_cuda_hlsl_metal_spirv_wgsl, texture_sm_4_1)] [require(glsl, IMAGE)]
    __subscript(UNSIGNED_TEXEL location) -> T { [require(ALL, texture_sm_4_1)] [__op("tex_load")] get; [require(ALL, texture_sm_4_1)] [__op("tex_store")] [nonmutating] set; }
}
STORAGE_TEXTURE(0, 2)
{
    STORE(IMAGE)
}
STORAGE_TEXTURE(0, 3)
{
    STORAGE_LOADS(ORDERED_IMAGE)
    STORE(ORDERED_IMAGE)
    [require(cpp_cuda_hlsl_metal_spirv_wgsl, texture_sm_4_1)] [require(glsl, ORDERED_IMAGE)]
    __subscript(UNSIGNED_TEXEL location) -> T { [require(ALL, texture_sm_4_1)] [__op("tex_load")] get; [require(ALL, texture_sm_4_1)] [__op("tex_store")] [nonmutating] set; }
}
STORAGE_TEXTURE(1, 1)
{
    [require(cpp_hlsl_spirv_wgsl, texture_sm_4_1_compute_fragment)] [require(glsl, IMAGE)] [__op("tex_load")] T Load(TEXEL location, int sampleIndex);
    [require(cpp_hlsl_spirv, texture_sm_4_1_compute_fragment)] [require(glsl, IMAGE)] T Load(TEXEL location, int sampleIndex, TEXEL offset) { return this.Load(location + offset, sampleIndex); }
    [require(hlsl_spirv, texture_sm_4_1_compute_fragment)] [__op("tex_load.status")] internal T __load(TEXEL location, int sampleIndex, out uint status);
    [require(cpp_hlsl)] [require(spirv, texture_sm_4_1_compute_fragment)] [require(glsl, IMAGE)] T Load(TEXEL location, int sampleIndex, TEXEL offset, out uint status) { return this.__load(location + offset, sampleIndex, status); }
    [require(cpp_hlsl_metal_spirv_wgsl, texture_sm_4_1_compute_fragment)] [require(glsl, IMAGE)]
    __subscript(UNSIGNED_TEXEL location, int sampleIndex) -> T { [require(cpp_glsl_hlsl_spirv_wgsl, texture_sm_4_1_compute_fragment)] [__op("tex_load")] get; [require(cpp_glsl_hlsl_spirv, texture_sm_4_1_compute_fragment)] [__op("tex_store")] [nonmutating] set; }
}

// `texture.mips[level][location]` and `texture.sample[index][location]`.

struct __TextureMip<T : ITexelElement, Shape : __ITextureShape, let isArray : int, let isCombined : int, let format : int>
{
    _Texture<T, Shape, isArray, 0, 0, 0, 0, isCombined, format> tex;
    int mip;
    __subscript(vector<int, isArray + Shape.dimensions> pos) -> T { get { return __textureLoad<T>(tex, pos, mip); } }
}
struct __TextureMips<T : ITexelElement, Shape : __ITextureShape, let isArray : int, let isCombined : int, let format : int>
{
    _Texture<T, Shape, isArray, 0, 0, 0, 0, isCombined, format> tex;
    __subscript(int mip) -> __TextureMip<T, Shape, isArray, isCombined, format> { get { return { tex, mip }; } }
}
extension<T : ITexelElement, Shape : __ITextureShape, let isArray : int, let isCombined : int, let format : int> _Texture<T, Shape, isArray, 0, 0, 0, 0, isCombined, format>
{
    property __TextureMips<T, Shape, isArray, isCombined, format> mips { get { return { this }; } }
}

struct __TextureSample<T : ITexelElement, Shape : __ITextureShape, let isArray : int, let isCombined : int, let format : int>
{
    _Texture<T, Shape, isArray, 1, 0, 0, 0, isCombined, format> tex;
    int sample;
    __subscript(vector<int, isArray + Shape.dimensions> pos) -> T { get { return __textureLoad<T>(tex, pos, this.sample); } }
}
struct __TextureSampleMS<T : ITexelElement, Shape : __ITextureShape, let isArray : int, let isCombined : int, let format : int>
{
    _Texture<T, Shape, isArray, 1, 0, 0, 0, isCombined, format> tex;
    __subscript(int sample) -> __TextureSample<T, Shape, isArray, isCombined, format> { get { return { tex, sample }; } }
}
extension<T : ITexelElement, Shape : __ITextureShape, let isArray : int, let isCombined : int, let format : int> _Texture<T, Shape, isArray, 1, 0, 0, 0, isCombined, format>
{
    property __TextureSampleMS<T, Shape, isArray, isCombined, format> sample { get { return { this }; } }
}

// Sizes, as `float`, `int` or `uint`.

#define OUT_X(TYPE) out TYPE width
#define OUT_XY(TYPE) out TYPE width, out TYPE height
#define OUT_XYZ(TYPE) out TYPE width, out TYPE height, out TYPE depth
#define OUT_X_LAYERS(TYPE) out TYPE width, out TYPE elements
#define OUT_XY_LAYERS(TYPE) out TYPE width, out TYPE height, out TYPE elements
#define SET_X(TYPE) width = __cast<TYPE>(size.x);
#define SET_XY(TYPE) width = __cast<TYPE>(size.x); height = __cast<TYPE>(size.y);
#define SET_XYZ(TYPE) width = __cast<TYPE>(size.x); height = __cast<TYPE>(size.y); depth = __cast<TYPE>(size.z);
#define SET_X_LAYERS(TYPE) width = __cast<TYPE>(size.x); elements = __cast<TYPE>(size.y);
#define SET_XY_LAYERS(TYPE) width = __cast<TYPE>(size.x); height = __cast<TYPE>(size.y); elements = __cast<TYPE>(size.z);

#define ANY_ACCESS(SHAPE, ARRAY, MULTISAMPLE) \
    extension<T : ITexelElement, let sampleCount : int, let access : int, let isShadow : int, let isCombined : int, let format : int> _Texture<T, SHAPE, ARRAY, MULTISAMPLE, sampleCount, access, isShadow, isCombined, format>
#define SIZE_AS(TYPE, SIZE, OUT, SET) \
    [require(ALL, texture_sm_4_1)] void GetDimensions(OUT(TYPE)) \
    { \
        SIZE size = __textureSize<SIZE>(this); \
        SET(TYPE) \
    } \
    [require(NOT_CUDA, texture_sm_4_1)] [require(cuda, raytracing_stages, texture_sm_4_1)] void GetDimensions(uint mipLevel, OUT(TYPE), out TYPE numberOfLevels) \
    { \
        SIZE size = __textureSize<SIZE>(this, mipLevel); \
        SET(TYPE) \
        numberOfLevels = __cast<TYPE>(__textureLevels(this)); \
    }
#define SIZES(SHAPE, ARRAY, SIZE, OUT, SET) \
    ANY_ACCESS(SHAPE, ARRAY, 0) { SIZE_AS(float, SIZE, OUT, SET) SIZE_AS(int, SIZE, OUT, SET) SIZE_AS(uint, SIZE, OUT, SET) }
#define MULTISAMPLE_SIZE_AS(TYPE, SIZE, OUT, SET) \
    [require(ALL, texture_sm_4_1)] void GetDimensions(OUT(TYPE), out TYPE sampleCount) \
    { \
        SIZE size = __textureSize<SIZE>(this); \
        SET(TYPE) \
        sampleCount = __cast<TYPE>(__textureSamples(this)); \
    }
#define MULTISAMPLE_SIZES(ARRAY, SIZE, OUT, SET) \
    ANY_ACCESS(__Shape2D, ARRAY, 1) { MULTISAMPLE_SIZE_AS(float, SIZE, OUT, SET) MULTISAMPLE_SIZE_AS(int, SIZE, OUT, SET) MULTISAMPLE_SIZE_AS(uint, SIZE, OUT, SET) }

SIZES(__Shape1D, 0, uint1, OUT_X, SET_X)
SIZES(__Shape1D, 1, uint2, OUT_X_LAYERS, SET_X_LAYERS)
SIZES(__Shape2D, 0, uint2, OUT_XY, SET_XY)
SIZES(__Shape2D, 1, uint3, OUT_XY_LAYERS, SET_XY_LAYERS)
SIZES(__Shape3D, 0, uint3, OUT_XYZ, SET_XYZ)
SIZES(__ShapeCube, 0, uint2, OUT_XY, SET_XY)
SIZES(__ShapeCube, 1, uint3, OUT_XY_LAYERS, SET_XY_LAYERS)
MULTISAMPLE_SIZES(0, uint2, OUT_XY, SET_XY)
MULTISAMPLE_SIZES(1, uint3, OUT_XY_LAYERS, SET_XY_LAYERS)

extension<T : ITexelElement, Shape : __ITextureShape, let isArray : int, let sampleCount : int, let access : int, let isShadow : int, let isCombined : int, let format : int> _Texture<T, Shape, isArray, 1, sampleCount, access, isShadow, isCombined, format>
{
    [require(glsl_hlsl_spirv, texture_sm_4_1_vertex_fragment_geometry)] [__op("tex_sample_position")] float2 GetSamplePosition(int s);
}

// Buffers whose elements the hardware converts.

#define TEXEL_BUFFER(ACCESS) \
    extension<T : ITexelElement, let format : int> _Texture<T, __ShapeBuffer, 0, 0, 0, ACCESS, 0, 0, format>
#define TEXEL_TARGETS glsl_hlsl_metal_spirv
#define TEXEL_BUFFER_LOADS(SIZE, READ) \
    [require(TEXEL_TARGETS, SIZE)] void GetDimensions(out uint dim) { dim = __textureSize<uint1>(this).x; } \
    [require(TEXEL_TARGETS, READ)] [__op("tex_load")] T Load(int location); \
    [require(hlsl_spirv, READ)] [__op("tex_load.status")] T Load(int location, out uint status);

TEXEL_BUFFER(0) : IArray<T>
{
    TEXEL_BUFFER_LOADS(texture_size, texture_sm_4_1)
    int getCount() { return __textureSize<uint1>(this).x; }
    __subscript(int index) -> T { [require(TEXEL_TARGETS, texture_sm_4_1)] [__op("tex_load")] get; }
    __subscript(uint index) -> T { [require(TEXEL_TARGETS, texture_sm_4_1)] [__op("tex_load")] get; }
    __subscript(vector<uint, 1> location) -> T { [require(TEXEL_TARGETS, texture_sm_4_1)] get { return this[location.x]; } }
}
TEXEL_BUFFER(1)
{
    TEXEL_BUFFER_LOADS(image_size, texture_sm_4_1_compute_fragment)
    __subscript(uint index) -> T { [require(TEXEL_TARGETS, texture_sm_4_1_compute_fragment)] [__op("tex_load")] get; [require(TEXEL_TARGETS, texture_sm_4_1_compute_fragment)] [__op("tex_store")] [nonmutating] set; }
}
TEXEL_BUFFER(3)
{
    TEXEL_BUFFER_LOADS(image_size, texture_sm_4_1_compute_fragment)
    __subscript(uint index) -> T { [require(TEXEL_TARGETS, texture_sm_4_1_compute_fragment)] [__op("tex_load")] get; [require(TEXEL_TARGETS, texture_sm_4_1_compute_fragment)] [__op("tex_store")] [nonmutating] set; }
}

typealias Buffer<T : ITexelElement, let format : int = 0> = _Texture<T, __ShapeBuffer, 0, 0, 0, 0, 0, 0, format>;
typealias RWBuffer<T : ITexelElement, let format : int = 0> = _Texture<T, __ShapeBuffer, 0, 0, 0, 1, 0, 0, format>;
typealias RasterizerOrderedBuffer<T : ITexelElement, let format : int = 0> = _Texture<T, __ShapeBuffer, 0, 0, 0, 3, 0, 0, format>;

// The names that programs use.

#define TEXTURE(NAME, SHAPE, ARRAY, MULTISAMPLE, ACCESS, COMBINED) \
    typealias NAME<T : ITexelElement = float4, let sampleCount : int = 0, let format : int = 0> = _Texture<T, SHAPE, ARRAY, MULTISAMPLE, sampleCount, ACCESS, 0, COMBINED, format>;
#define EVERY_ACCESS(SUFFIX, SHAPE, ARRAY) \
    TEXTURE(Texture##SUFFIX, SHAPE, ARRAY, 0, 0, 0) \
    TEXTURE(RWTexture##SUFFIX, SHAPE, ARRAY, 0, 1, 0) \
    TEXTURE(WTexture##SUFFIX, SHAPE, ARRAY, 0, 2, 0) \
    TEXTURE(RasterizerOrderedTexture##SUFFIX, SHAPE, ARRAY, 0, 3, 0) \
    TEXTURE(Sampler##SUFFIX, SHAPE, ARRAY, 0, 0, 1) \
    TEXTURE(RWSampler##SUFFIX, SHAPE, ARRAY, 0, 1, 1) \
    TEXTURE(WSampler##SUFFIX, SHAPE, ARRAY, 0, 2, 1) \
    TEXTURE(RasterizerOrderedSampler##SUFFIX, SHAPE, ARRAY, 0, 3, 1)
#define SHADOW(SUFFIX, SHAPE, ARRAY, MULTISAMPLE) \
    typealias DepthTexture##SUFFIX<let format : int = 0> = _Texture<float, SHAPE, ARRAY, MULTISAMPLE, 0, 0, 1, 0, format>; \
    typealias Sampler##SUFFIX##Shadow<let format : int = 0> = _Texture<float, SHAPE, ARRAY, MULTISAMPLE, 0, 0, 1, 1, format>;

EVERY_ACCESS(1D, __Shape1D, 0)
EVERY_ACCESS(1DArray, __Shape1D, 1)
EVERY_ACCESS(2D, __Shape2D, 0)
EVERY_ACCESS(2DArray, __Shape2D, 1)
EVERY_ACCESS(3D, __Shape3D, 0)
TEXTURE(FeedbackTexture2D, __Shape2D, 0, 0, 4, 0)
TEXTURE(FeedbackTexture2DArray, __Shape2D, 1, 0, 4, 0)
TEXTURE(Texture2DMS, __Shape2D, 0, 1, 0, 0)
TEXTURE(RWTexture2DMS, __Shape2D, 0, 1, 1, 0)
TEXTURE(Sampler2DMS, __Shape2D, 0, 1, 0, 1)
TEXTURE(RWSampler2DMS, __Shape2D, 0, 1, 1, 1)
TEXTURE(Texture2DMSArray, __Shape2D, 1, 1, 0, 0)
TEXTURE(RWTexture2DMSArray, __Shape2D, 1, 1, 1, 0)
TEXTURE(Sampler2DMSArray, __Shape2D, 1, 1, 0, 1)
TEXTURE(RWSampler2DMSArray, __Shape2D, 1, 1, 1, 1)
TEXTURE(TextureCube, __ShapeCube, 0, 0, 0, 0)
TEXTURE(SamplerCube, __ShapeCube, 0, 0, 0, 1)
TEXTURE(TextureCubeArray, __ShapeCube, 1, 0, 0, 0)
TEXTURE(SamplerCubeArray, __ShapeCube, 1, 0, 0, 1)
SHADOW(1D, __Shape1D, 0, 0)
SHADOW(1DArray, __Shape1D, 1, 0)
SHADOW(2D, __Shape2D, 0, 0)
SHADOW(2DArray, __Shape2D, 1, 0)
SHADOW(2DMS, __Shape2D, 0, 1)
SHADOW(2DMSArray, __Shape2D, 1, 1)
SHADOW(3D, __Shape3D, 0, 0)
SHADOW(Cube, __ShapeCube, 0, 0)
SHADOW(CubeArray, __ShapeCube, 1, 0)

typealias texture2D = Texture2D;

extension<Shape : __ITextureShape1D2D3D, let format : int> _Texture<float, Shape, 0, 0, 0, 1, 0, 0, format>
{
    [require(glsl_hlsl_metal_spirv, atomic_glsl_hlsl_nvapi_cuda_metal_float1)]
    void InterlockedAddF32(vector<uint, Shape.dimensions> coord, float value, out float originalValue) { originalValue = __atomic_add(this[coord], value); }
    [require(glsl_hlsl_metal_spirv, atomic_glsl_hlsl_nvapi_cuda_metal_float1)]
    float InterlockedAddF32(vector<uint, Shape.dimensions> coord, float value) { return __atomic_add(this[coord], value); }
}

// A texture with its own sampler and its two parts.
extension<T : ITexelElement, Shape : __ITextureShape, let isArray : int, let isMS : int, let sampleCount : int, let isShadow : int, let format : int> _Texture<T, Shape, isArray, isMS, sampleCount, 0, isShadow, 1, format>
{
    [__op("tex_part")] _Texture<T, Shape, isArray, isMS, sampleCount, 0, isShadow, 0, format> __getTexture();
    [__op("tex_part")] SamplerState __getSampler();
    [__op("tex_part")] SamplerComparisonState __getComparisonSampler();
}
__generic<T : ITexelElement, Shape : __ITextureShape, let isArray : int, let isMS : int, let sampleCount : int, let access : int, let isShadow : int, let format : int, S>
[__op("tex_combine")]
_Texture<T, Shape, isArray, isMS, sampleCount, access, isShadow, 1, format> __makeCombinedTextureSampler(_Texture<T, Shape, isArray, isMS, sampleCount, access, isShadow, 0, format> texture, S sampler);
__generic<T : ITexelElement, Shape : __ITextureShape, let isArray : int, let isMS : int, let sampleCount : int, let access : int, let isShadow : int, let isCombined : int, let format : int>
[__op("tex_part")]
_Texture<T, Shape, isArray, isMS, sampleCount, access, isShadow, 0, format> __extractImage(_Texture<T, Shape, isArray, isMS, sampleCount, access, isShadow, isCombined, format> combinedSampler);
