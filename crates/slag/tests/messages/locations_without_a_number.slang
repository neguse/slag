// targets: spirv hlsl
// The members of a struct get the locations from the first one on, and behind the last number there is none.
struct Lit
{
    float4 color;
    float4 glow;
};

[shader("fragment")]
void paint(float2 at : AT, [[vk::location(-1)]] out Lit far)
{
    far = { at.xyxy, at.yxyx };
}

[shader("fragment")]
void shade([[vk::location(4294967295)]] float2 at : AT, out float4 color : SV_Target)
{
    color = at.xyxy;
}
