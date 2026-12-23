struct Shown
{
    float4 place : SV_Position;
    uint number : SV_VertexID;
    uint instance : SV_InstanceID;
}

[shader("vertex")]
Shown corner(uint2 number : SV_VertexID, uint instance : sv_instanceid, bool view : SV_ViewID)
{
    return { float4(0), number.x, instance };
}

struct Nested
{
    float near : SV_DepthLessEqual;
}
struct Depths
{
    Nested parts[1];
}

[shader("fragment")]
Depths pixel(
    Shown shown,
    inout bool front : SV_IsFrontFace,
    inout uint coverage : SV_Coverage,
    float2 at : SV_VulkanSamplePosition,
    uint other : SV_Nothing,
    out float depth : SV_Depth0)
{
    depth = 0;
    return {};
}

struct Vertex
{
    float4 place : SV_Position;
    bool hidden : SV_CullPrimitive;
}

[shader("mesh")]
[numthreads(1, 1, 1)]
[outputtopology("triangle")]
void mesh(int2 id : SV_GroupID, float where : SV_GroupIndex, out vertices Vertex v[3], out indices uint3 t[1])
{
    SetMeshOutputCounts(0, 0);
}
