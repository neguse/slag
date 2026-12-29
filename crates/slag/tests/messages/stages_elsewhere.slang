// targets: metal wgsl hlsl
// Metal divides patches without a shader, and browsers have neither these stages nor geometry shaders.

struct Corner
{
    float4 place : SV_Position;
};

struct Factors
{
    float edges[3] : SV_TessFactor;
    float inside : SV_InsideTessFactor;
};

Factors factors()
{
    return { { 1, 1, 1 }, 1 };
}

[shader("hull")]
[domain("tri")]
[partitioning("integer")]
[outputtopology("triangle_cw")]
[outputcontrolpoints(3)]
[patchconstantfunc("factors")]
Corner hull(uint i : SV_OutputControlPointID)
{
    return { float4(i) };
}
