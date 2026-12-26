// targets: spirv hlsl
// The hardware gives and takes a value only in certain places, and a value of the program needs a stage that gives it.

struct Corner
{
    float4 place : SV_Position;
    float3 color : COLOR;
};
struct Numbered
{
    float4 place : SV_Position;
    uint primitive : SV_PrimitiveID;
};
struct Factors
{
    float edges[3] : SV_TessFactor;
    float inside : SV_InsideTessFactor;
};
struct Detailed
{
    float4 place : SV_Position;
    float detail : SV_InsideTessFactor;
};

[shader("geometry")]
[maxvertexcount(3)]
void strip(triangle Numbered v[3], float3 tint : TINT, inout TriangleStream<Corner> to)
{
    for (int i = 0; i < 3; i++)
        to.Append({ v[i].place, tint * v[i].primitive });
}

Factors fold(InputPatch<Corner, 3> from, uint i : SV_OutputControlPointID, float4 place : SV_Position)
{
    return { { place.x, 1, 1 }, i };
}
[shader("hull")]
[domain("tri")]
[partitioning("integer")]
[outputtopology("triangle_cw")]
[outputcontrolpoints(3)]
[patchconstantfunc("fold")]
Corner shape(InputPatch<Corner, 3> from, uint i : SV_OutputControlPointID)
{
    return from[i];
}

Factors fold_with_tint(InputPatch<Corner, 3> from, float2 tint : TINT)
{
    return { { 1, 1, 1 }, tint.x };
}
[shader("hull")]
[domain("tri")]
[partitioning("integer")]
[outputtopology("triangle_cw")]
[outputcontrolpoints(3)]
[patchconstantfunc("fold_with_tint")]
Detailed detail(InputPatch<Corner, 3> from, uint i : SV_OutputControlPointID, float2 tint : TINT)
{
    return { from[i].place, tint.x };
}

[shader("mesh")]
[numthreads(1, 1, 1)]
[outputtopology("triangle")]
void surface(
    float3 tint : TINT,
    out vertices Corner v[3],
    out indices uint3 t[1],
    out primitives Corner p[1])
{
    SetMeshOutputCounts(3, 1);
    Corner c = { float4(1), tint };
    v[0] = c;
    v[1] = c;
    v[2] = c;
    t[0] = uint3(0, 1, 2);
    p[0] = c;
}

RWStructuredBuffer<float3> data;

[shader("compute")]
[numthreads(1, 1, 1)]
void fill(uint i : SV_GroupIndex, float3 tint : TINT)
{
    data[i] = tint;
}
