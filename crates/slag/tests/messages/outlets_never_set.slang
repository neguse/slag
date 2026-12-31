// targets: spirv hlsl
// What goes to a place for vertices that is no parameter reaches nobody.

struct Corner { float4 position : SV_Position; int number : NUMBER; }

void fill(OutputVertices<Corner, 3> all) { all[0] = {}; }

[numthreads(1, 1, 1)]
[outputtopology("triangle")]
[shader("mesh")]
void mesh(uint i : SV_GroupIndex, OutputVertices<Corner, 3> corners, OutputIndices<uint3, 1> faces)
{
    SetMeshOutputCounts(3, 1);
    for (int k = 0; k < 3; k++)
        corners[k] = { float4(k), k };
    faces[0] = uint3(0, 1, 2);

    OutputVertices<Corner, 3> parts;
    parts[i].position.x = 1;
    OutputVertices<Corner, 3> wholes;
    fill(wholes);
    OutputIndices<uint3, 1> numbers;
    numbers[0] = uint3(0, 1, 2);
    OutputVertices<Corner, 3> sometimes;
    if (i == 1)
        sometimes = corners;
    sometimes[2].number = 4;
}

void give(inout PointStream<Corner> stream, Corner corner) { stream.Append(corner); }

[maxvertexcount(2)]
[shader("geometry")]
void points(point Corner corners[1], inout PointStream<Corner> stream)
{
    PointStream<Corner> other;
    give(other, corners[0]);
    give(stream, corners[0]);
}
