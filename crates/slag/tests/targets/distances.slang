// targets: spirv glsl hlsl dxil
// Clip distances whose numbers do not follow the order of the declarations.

struct Clipped
{
    float4 position : SV_Position;
    float last : SV_ClipDistance3;
    float middle[2] : SV_ClipDistance1;
    float first : SV_ClipDistance0;
    float hidden[2] : SV_CullDistance;
}

[shader("vertex")]
Clipped clip(float4 at : POSITION)
{
    Clipped v;
    v.position = at;
    v.last = at.w;
    v.middle = { at.y, at.z };
    v.first = at.x;
    v.hidden = { at.x + 1, at.y + 1 };
    return v;
}

[shader("geometry")]
[maxvertexcount(3)]
void widen(triangle Clipped v[3], inout TriangleStream<Clipped> output)
{
    for (int i = 0; i < 3; i++)
    {
        Clipped one = v[i];
        one.first = v[2 - i].middle[i & 1];
        output.Append(one);
    }
}

[shader("mesh")]
[numthreads(3, 1, 1)]
[outputtopology("triangle")]
void build(uint i : SV_GroupThreadID, OutputVertices<Clipped, 3> vertices, OutputIndices<uint3, 1> indices)
{
    SetMeshOutputCounts(3, 1);
    vertices[i] = clip(float4(i));
    vertices[i].middle[1] = 2;
    vertices[i].first = 3;
    indices[0] = uint3(0, 1, 2);
}

[shader("fragment")]
float4 fade(Clipped v) : SV_Target
{
    return float4(v.first, v.middle[0], v.middle[1], v.last) * v.hidden[1];
}
