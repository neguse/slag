struct Light { float4 color; Texture2D shadow; SamplerState filter; }
struct Scene { Light sun; RWStructuredBuffer<uint> count; }
ParameterBlock<Scene> scene;
ConstantBuffer<Light> light;
uniform Light loose[2];
Texture2D<float> one;
Sampler2D both[2];
SamplerState many[];
AppendStructuredBuffer<float4> list;
[format("rgba8")] RWTexture2D<float4> image;
RWByteAddressBuffer raw;
[shader("compute")] [numthreads(1, 1, 1)] void main(uniform float scale, uniform Light extra) {}
