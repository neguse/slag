// An output whose semantic names no render target goes to the one with the number of its location.

struct Lit
{
    float4 color;
    float4 glow;
};

[shader("fragment")]
void paint(
    float2 at : AT,
    [[vk::location(3)]] out Lit far,
    out float4 free : FREE,
    [[vk::location(1)]] out float4 near : NEAR)
{
    far = { at.xyxy, at.yxyx };
    free = at.xxyy;
    near = at.yyxx;
}

// Only Vulkan takes the location before the number in a semantic.
struct Named
{
    [[vk::location(1)]] float4 one : SV_Target0;
    [[vk::location(0)]] float4 two : SV_Target2;
};

[shader("fragment")]
Named name(float2 at : AT)
{
    return { at.xyxy, at.yxyx };
}
