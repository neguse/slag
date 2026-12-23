struct Material { float4 color; Texture2D map; }
[[vk::binding(3, 1)]] Texture2D a : register(t5, space2);
Texture2D b : register(t1);
Texture2D c;
[[vk::binding(0)]] SamplerState d;
[[vk::binding(0, 4)]] ParameterBlock<Material> e : register(space3);
ParameterBlock<Material> f;
[[vk::push_constant]] ConstantBuffer<float4> g;
cbuffer h : register(b2) { float4 h0 : packoffset(c1); float2 h1 : packoffset(c0.y); }
RWStructuredBuffer<float> i[3] : register(u4);
RWStructuredBuffer<float> j;
uniform float k;
[shader("fragment")] void main() {}
