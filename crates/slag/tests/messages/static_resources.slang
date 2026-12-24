Texture2D texture;
SamplerState sampler;

struct Material { float4 color; Texture2D map; }

static Material material;
static AppendStructuredBuffer<int> list;
static ConstantBuffer<Material> constants = {};
static ParameterBlock<Material> block;
static RaytracingAccelerationStructure scene;

groupshared static Texture2D for_all;
static globallycoherent RWTexture2D<float4> image;
namespace Inside { static Material hidden; }

// Each run of the shader can choose among these.
static Texture2D chosen = texture;
static SamplerState samplers[2];
static RWByteAddressBuffer bytes;
static const Material fixed = { float4(1), texture };
static __DynamicResource any_kind;
