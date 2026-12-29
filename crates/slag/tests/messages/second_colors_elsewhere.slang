// targets: metal wgsl hlsl

struct Painted
{
    [[vk::location(1)]] float4 color;
    [[vk::location(1), vk::index(1)]] float4 factor;
};

[shader("fragment")]
Painted paint()
{
    return { 1, 2 };
}
