// targets: hlsl dxil
// Whoever appends to a stream of Direct3D has to name a value.
struct Nothing { }

[shader("geometry")]
[maxvertexcount(3)]
void build(triangle Nothing corners[3], inout TriangleStream<Nothing> stream)
{
    for (int k = 0; k < 3; k++)
        stream.Append(corners[k]);
}
