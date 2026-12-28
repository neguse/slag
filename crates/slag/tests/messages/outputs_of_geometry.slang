struct Vertex
{
    float4 place : SV_Position;
}

[shader("geometry")]
void without_a_number(triangle Vertex v[3], inout TriangleStream<Vertex> stream)
{
    stream.Append(v[0]);
}

[shader("geometry")]
[maxvertexcount(3)]
void without_a_stream(triangle Vertex v[3])
{
}
