// What a sample would read: textures that note it, and questions about the texels.

[sealed]
[builtin]
interface __BuiltinSamplerFeedbackType {}

[sealed] [__magic("feedback min_mip")]
struct SAMPLER_FEEDBACK_MIN_MIP : __BuiltinSamplerFeedbackType, ITexelElement
{
    typealias Element = float;
    static const int elementCount = 1;
    __init(float x) {}
}
[sealed] [__magic("feedback mip_region")]
struct SAMPLER_FEEDBACK_MIP_REGION_USED : __BuiltinSamplerFeedbackType, ITexelElement
{
    typealias Element = float;
    static const int elementCount = 1;
    __init(float x) {}
}

#define FEEDBACK(TEXTURE, N) \
    [require(cpp_hlsl)] [__op("tex_feedback.min")] void WriteSamplerFeedback<S : ITexelElement>(TEXTURE<S> tex, SamplerState samp, vector<float, N> location, float clamp); \
    [require(cpp_hlsl)] [__op("tex_feedback.bias.min")] void WriteSamplerFeedbackBias<S : ITexelElement>(TEXTURE<S> tex, SamplerState samp, vector<float, N> location, float bias, float clamp); \
    [require(cpp_hlsl)] [__op("tex_feedback.grad.min")] void WriteSamplerFeedbackGrad<S : ITexelElement>(TEXTURE<S> tex, SamplerState samp, vector<float, N> location, vector<float, N> ddx, vector<float, N> ddy, float clamp); \
    [require(cpp_hlsl)] [__op("tex_feedback.level")] void WriteSamplerFeedbackLevel<S : ITexelElement>(TEXTURE<S> tex, SamplerState samp, vector<float, N> location, float lod); \
    [require(cpp_hlsl)] [__op("tex_feedback")] void WriteSamplerFeedback<S : ITexelElement>(TEXTURE<S> tex, SamplerState samp, vector<float, N> location); \
    [require(cpp_hlsl)] [__op("tex_feedback.bias")] void WriteSamplerFeedbackBias<S : ITexelElement>(TEXTURE<S> tex, SamplerState samp, vector<float, N> location, float bias); \
    [require(cpp_hlsl)] [__op("tex_feedback.grad")] void WriteSamplerFeedbackGrad<S : ITexelElement>(TEXTURE<S> tex, SamplerState samp, vector<float, N> location, vector<float, N> ddx, vector<float, N> ddy);

extension<T : __BuiltinSamplerFeedbackType> _Texture<T, __Shape2D, 0, 0, 0, 4, 0, 0, 0> where T : ITexelElement
{
    FEEDBACK(Texture2D, 2)
}
extension<T : __BuiltinSamplerFeedbackType> _Texture<T, __Shape2D, 1, 0, 0, 4, 0, 0, 0> where T : ITexelElement
{
    FEEDBACK(Texture2DArray, 3)
}

// The block of texels that a sample reads in one of its two levels.

[require(glsl_hlsl_spirv, texturefootprint)]
struct __TextureFootprintData<let ND : int>
{
    typealias Anchor = vector<uint, ND>;
    typealias Offset = vector<uint, ND>;
    typealias Mask = uint2;
    typealias LOD = uint;
    typealias Granularity = uint;

    internal Anchor _anchor;
    internal Offset _offset;
    internal Mask _mask;
    internal LOD _lod;
    internal Granularity _granularity;

    property anchor : Anchor { get { return _anchor; } }
    property offset : Offset { get { return _offset; } }
    property mask : Mask { get { return _mask; } }
    property lod : LOD { get { return _lod; } }
    property granularity : Granularity { get { return _granularity; } }
}
struct TextureFootprint<let ND : int> : __TextureFootprintData<ND>
{
    bool _isSingleLevel;
    property isSingleLevel : bool { get { return _isSingleLevel; } }
}
typealias TextureFootprint2D = TextureFootprint<2>;
typealias TextureFootprint3D = TextureFootprint<3>;

#define RESULTS out V anchor, out V offset, out uint2 mask, out uint lod, out uint size
[__op("tex_footprint")] bool __footprint<X, C, V>(X texture, SamplerState s, C coords, uint granularity, bool coarse, RESULTS);
[__op("tex_footprint.bias")] bool __footprintBias<X, C, V>(X texture, SamplerState s, C coords, float bias, uint granularity, bool coarse, RESULTS);
[__op("tex_footprint.min")] bool __footprintClamp<X, C, V>(X texture, SamplerState s, C coords, float clamp, uint granularity, bool coarse, RESULTS);
[__op("tex_footprint.bias.min")] bool __footprintBiasClamp<X, C, V>(X texture, SamplerState s, C coords, float bias, float clamp, uint granularity, bool coarse, RESULTS);
[__op("tex_footprint.level")] bool __footprintLevel<X, C, V>(X texture, SamplerState s, C coords, float level, uint granularity, bool coarse, RESULTS);
[__op("tex_footprint.grad")] bool __footprintGrad<X, C, V>(X texture, SamplerState s, C coords, C dx, C dy, uint granularity, bool coarse, RESULTS);
[__op("tex_footprint.grad.min")] bool __footprintGradClamp<X, C, V>(X texture, SamplerState s, C coords, C dx, C dy, float clamp, uint granularity, bool coarse, RESULTS);

#define PLACE FootprintGranularity granularity, SamplerState sampler, Coords coords
#define PARTS granularity, COARSE, f._anchor, f._offset, f._mask, f._lod, f._granularity
#define ASK(CALL) { Footprint f; f._isSingleLevel = CALL; return f; }
#define QUERIES(LEVEL) \
    [require(glsl_spirv, texturefootprint)] Footprint queryFootprint##LEVEL(PLACE) ASK(__footprint(this, sampler, coords, PARTS)) \
    [require(glsl_spirv, texturefootprint)] Footprint queryFootprint##LEVEL##Bias(PLACE, float lodBias) ASK(__footprintBias(this, sampler, coords, lodBias, PARTS)) \
    [require(glsl_spirv, texturefootprintclamp)] Footprint queryFootprint##LEVEL##Clamp(PLACE, float lodClamp) ASK(__footprintClamp(this, sampler, coords, lodClamp, PARTS)) \
    [require(glsl_spirv, texturefootprintclamp)] Footprint queryFootprint##LEVEL##BiasClamp(PLACE, float lodBias, float lodClamp) ASK(__footprintBiasClamp(this, sampler, coords, lodBias, lodClamp, PARTS)) \
    [require(glsl_spirv, texturefootprint)] Footprint queryFootprint##LEVEL##Level(PLACE, float lod) ASK(__footprintLevel(this, sampler, coords, lod, PARTS)) \
    [require(glsl_spirv, texturefootprint)] Footprint queryFootprint##LEVEL##Grad(PLACE, Coords dx, Coords dy) ASK(__footprintGrad(this, sampler, coords, dx, dy, PARTS)) \
    [require(glsl_spirv, texturefootprintclamp)] Footprint queryFootprint##LEVEL##GradClamp(PLACE, Coords dx, Coords dy, float lodClamp) ASK(__footprintGradClamp(this, sampler, coords, dx, dy, lodClamp, PARTS))

extension<T : ITexelElement, Shape : __ITextureShape, let sampleCount : int, let isShadow : int, let format : int> _Texture<T, Shape, 0, 0, sampleCount, 0, isShadow, 0, format>
{
    typealias Coords = vector<float, Shape.dimensions>;
    typealias Footprint = TextureFootprint<Shape.dimensions>;
    typealias __FootprintData = __TextureFootprintData<Shape.dimensions>;
    typealias FootprintGranularity = Footprint.Granularity;

#define COARSE true
    QUERIES(Coarse)
#undef COARSE
#define COARSE false
    QUERIES(Fine)
}
