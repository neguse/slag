// targets: spirv metal hlsl dxil wgsl
// SPIR-V tells the two apart by their stages. Metal has the name for itself, so there both get another one.
struct Corner
{
    float4 at : SV_Position;
    float2 uv : UV;
};

[shader("vertex")]
Corner main(uint i : SV_VertexID)
{
    return { float4(i & 1, i >> 1, 0, 1), float2(i & 1, i >> 1) };
}

[shader("fragment")]
float4 main(Corner c) : SV_Target
{
    return float4(c.uv, 0, 1);
}
