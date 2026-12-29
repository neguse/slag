// targets: spirv metal wgsl glsl hlsl
// The name says GLSL, but many programs for Vulkan write HLSL in such files.
struct Push { float4x4 model; uint first; };
[[vk::push_constant]] Push push;

cbuffer Scene : register(b1)
{
    float4x4 projection;
    float scales[2];
    float bias;
}

struct Input
{
    [[vk::location(0)]] float3 position : POSITION0;
    [[vk::location(2)]] float2 uv : TEXCOORD0;
};

struct Output
{
    float4 position : SV_Position;
    [[vk::location(1)]] float2 uv : TEXCOORD0;
};

Output main(Input input, uint vertex : SV_VertexID)
{
    Output output;
    float4 world = mul(push.model, float4(input.position, 1.0));
    output.position = mul(projection, world * scales[(vertex + push.first) & 1]);
    output.uv = input.uv + bias;
    return output;
}
