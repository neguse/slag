// targets: spirv metal hlsl dxil
// A field may use what a `float3` leaves of its register. Metal has no such place behind a `float3`, but behind a `packed_float3`.
cbuffer Light
{
    float3 direction : packoffset(c0);
    float power : packoffset(c0.w);
    float2 size : packoffset(c1.y);
    float3 color : packoffset(c3);
    float3 shade : packoffset(c4.y);
}
RWStructuredBuffer<float4> results;

[shader("compute")]
[numthreads(1, 1, 1)]
void light()
{
    results[0] = float4(direction, power);
    results[1] = float4(color, size.x);
    results[2] = float4(shade, size.y);
}
