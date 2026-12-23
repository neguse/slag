// A constant outside of functions has one value for the whole shader, so nothing that runs can give it.

cbuffer Settings { float gain; float3 weights; }
struct Set { Texture2D<float4> image; float scale; }
ParameterBlock<Set> set;
Texture2D<float4> image;
SamplerState smooth;
RWStructuredBuffer<float> written;
static float level = 1;
[[vk::constant_id(0)]] const float exposure = 2;

float twice(float x) { return 2 * x; }

static const float from_host = 2 * gain;
static const float from_part = weights.yx[1];
static const float from_static = max(level, 1.0);
static const float from_function = twice(3);
static const float from_buffer = written[0];
static const float list[2] = { exposure, level };

// These are fine. A name for a resource is as good as the resource itself, and nobody writes to this texture.
static const Texture2D<float4> alias = set.image;
static const float from_texture = image.SampleLevel(smooth, float2(0, 0), 0).x;
static const float half_exposure = exposure / 2;
static const float2 ends = float2(sqrt(2.0), half_exposure);

void in_function()
{
    static const float local = gain;
}
struct Holder { static const float inside = level; }
static let loose : float = level;
