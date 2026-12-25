// targets: spirv glsl hlsl dxil
// A function for a patch can give the factors of tessellation as vectors. The hardware has arrays of them.

struct Corner
{
    float4 at : SV_Position;
};

struct Factors
{
    float4 edges : SV_TessFactor;
    float2 inside : SV_InsideTessFactor;
};

uniform float4 wanted;

Factors measure(InputPatch<Corner, 4> patch)
{
    Factors f;
    f.edges = wanted;
    f.inside = wanted.xw * patch[0].at.w;
    return f;
}

[shader("hull")]
[domain("quad")]
[partitioning("integer")]
[outputtopology("triangle_cw")]
[outputcontrolpoints(4)]
[patchconstantfunc("measure")]
Corner corners(InputPatch<Corner, 4> patch, uint i : SV_OutputControlPointID)
{
    return patch[i];
}
