// targets: spirv metal hlsl
struct Material
{
    float4 color;
    float4 glow;
}

struct Painted
{
    Material material : SV_Target0;
    float4 debug : SV_Target1;
}

[shader("fragment")]
Painted paint(float2 at : TEXCOORD, float2 light : texcoord, float2 dust : TexCoord1)
{
    return { { at.xyxy, light.xyxy }, dust.xyxy };
}

struct Loose
{
    float4 glow : GLOW;
    float4 color : SV_Target0;
    float4 more : MORE;
}

[shader("fragment")]
Loose spread(float2 at : TEXCOORD)
{
    return { at.xyxy, at.yxyx, at.xxyy };
}

struct Placed
{
    float4 position : SV_Position;
}

struct Shown
{
    Placed placed;
    float4 screen : SV_Position;
    row_major float3x2 turn : TURN;
    float4 tint : TURN2;
}

[shader("vertex")]
Shown show(float4 at : POSITION)
{
    return { { at }, at, float3x2(0), at };
}

struct Clipped
{
    float4 position : SV_Position;
    float near[2] : SV_ClipDistance;
    float far : SV_ClipDistance;
}

[shader("vertex")]
Clipped clip(float4 at : POSITION)
{
    return { at, { at.x, at.y }, at.z };
}

[shader("vertex")]
float4 twice(float3 color : COLOR, out float3 passed : COLOR, out float3 again : COLOR) : SV_Position
{
    passed = color;
    again = color;
    return float4(color, 1);
}
