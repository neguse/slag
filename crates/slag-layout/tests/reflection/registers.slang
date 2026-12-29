struct Material { float4 color; Texture2D map; }
[[vk::binding(3, 1)]] Texture2D a : register(t5, space2);
Texture2D b : register(t1);
Texture2D c;
[[vk::binding(0)]] SamplerState d;
SamplerState e : register(s2);
ParameterBlock<Material> f;
cbuffer g : register(b2) { float4 g0; }
RWStructuredBuffer<float> h : register(u4);
RWStructuredBuffer<float> i;
uniform float j;
[shader("fragment")] void main() {}
