// targets: metal wgsl hlsl

struct Types
{
    [[vk::location(0)]] float4 color;
    [[vk::location(0), vk::index(1)]] float3 factor;
};

[shader("fragment")]
Types types()
{
    return { 1, 2 };
}

[shader("fragment")]
void alone([[vk::location(0), vk::index(1)]] out float4 factor)
{
    factor = 1;
}

struct Three
{
    [[vk::location(0)]] float4 color;
    [[vk::location(0), vk::index(1)]] float4 factor;
    [[vk::location(1)]] float4 other;
};

[shader("fragment")]
Three three()
{
    return { 1, 2, 3 };
}
