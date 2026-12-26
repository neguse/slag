struct Corner_0
{
    float4 place_0 : SV_Position;
    uint rate_0 : SV_ShadingRate;
};

struct strip_Input_0
{
    float4 from_1 : AT;
};

struct Corner_1
{
    float4 place_1 : SV_Position;
    uint rate_1 : SV_ShadingRate;
};

struct Point_0
{
    float4 place_2 : SV_Position;
};

struct Shape_0
{
    uint rate_2 : SV_ShadingRate;
};

Corner_0 place(float4 at_0 : AT)
{
    Corner_0 _S1 = { at_0, uint(at_0.x) };
    return _S1;
}

[shader("geometry")]
[maxvertexcount(1)]
void strip(point strip_Input_0 from_0[1L], inout PointStream<Corner_1> to_0)
{
    Corner_1 _S2 = { from_0[int(0)].from_1, 1U };
    to_0.Append(_S2);
}

[shader("mesh")]
[numthreads(3, 1, 1)]
[outputtopology("triangle")]
void build(uint3 i_0 : SV_GroupThreadID, out vertices Point_0 vertices_0[3L], out indices uint3 indices_0[1L], out primitives Shape_0 shapes_0[1L])
{
    uint i_1 = i_0.x;
    SetMeshOutputCounts(3U, 1U);
    vertices_0[i_1].place_2 = (float4)float(i_1);
    indices_0[0U] = uint3(0U, 1U, 2U);
    shapes_0[0U].rate_2 = 5U;
}

float4 shade(uint rate_3 : SV_ShadingRate) : SV_Target
{
    return (float4)float(rate_3);
}
