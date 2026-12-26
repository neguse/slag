// targets: spirv hlsl
// No stage comes after these, or only the vertices and primitives that they make go on.

struct Corner
{
    float4 place : SV_Position;
};
struct Payload
{
    float4 color;
};
groupshared Payload given;

[shader("compute")]
[numthreads(1, 1, 1)]
float4 sum(uint i : SV_GroupIndex) : SV_Target
{
    return i;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void count(uint i : SV_GroupIndex, inout float4 total : TOTAL)
{
    total += i;
}

[shader("amplification")]
[numthreads(1, 1, 1)]
void start(out float4 color : COLOR)
{
    color = 1;
    DispatchMesh(1, 1, 1, given);
}

[shader("geometry")]
[maxvertexcount(1)]
void point_out(point Corner v[1], inout PointStream<Corner> to, out float4 color : COLOR)
{
    color = 1;
    to.Append(v[0]);
}

[shader("mesh")]
[numthreads(1, 1, 1)]
[outputtopology("triangle")]
float4 surface(out vertices Corner v[3], out indices uint3 t[1]) : COLOR
{
    SetMeshOutputCounts(3, 1);
    for (int i = 0; i < 3; i++)
        v[i] = { float4(1) };
    t[0] = uint3(0, 1, 2);
    return 1;
}
