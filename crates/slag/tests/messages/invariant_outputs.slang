// targets: metal wgsl
struct Out
{
    [[vk::invariant]] float4 place : SV_Position;
    [[vk::invariant]] float3 light : LIGHT;
}

[shader("vertex")]
Out lit(float4 at : AT, float3 from : FROM)
{
    return { at * 2.0 + float4(from, 1.0), from * at.x + at.yzw };
}
