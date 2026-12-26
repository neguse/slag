// targets: spirv hlsl
// A geometry shader gets as many vertices as its primitive has.

struct Corner
{
    float4 place : SV_Position;
}

[shader("geometry")]
[maxvertexcount(3)]
void many(triangle Corner corners[7], inout TriangleStream<Corner> stream)
{
    stream.Append(corners[6]);
}

[shader("geometry")]
[maxvertexcount(3)]
void few(lineadj Corner corners[2], inout LineStream<Corner> stream)
{
    stream.Append(corners[1]);
}

[shader("geometry")]
[maxvertexcount(3)]
void none(line Corner corner, inout LineStream<Corner> stream)
{
    stream.Append(corner);
}

[shader("geometry")]
[maxvertexcount(3)]
void unknown(point Corner corners[], inout PointStream<Corner> stream)
{
    stream.Append(corners[0]);
}

[shader("geometry")]
[maxvertexcount(3)]
void right(triangleadj Corner corners[6], inout TriangleStream<Corner> stream)
{
    stream.Append(corners[5]);
}

[shader("geometry")]
[maxvertexcount(3)]
void loose(triangle Corner corners[3], float3 weights[4] : WEIGHTS, uniform float factors[2], inout TriangleStream<Corner> stream)
{
    stream.Append({ corners[0].place * weights[3].x * factors[1] });
}
