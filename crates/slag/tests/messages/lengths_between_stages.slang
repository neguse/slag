// targets: spirv
[vk::constant_id(1)] const int COUNT = 3;
struct Corner { float4 at : SV_Position; float parts[COUNT] : PARTS; };
struct Row { float values[COUNT]; };
StructuredBuffer<Row> rows;

[shader("vertex")]
Corner corner(uint i : SV_VertexID)
{
    Corner c;
    c.at = float(i);
    for (int k = 0; k < COUNT; k++)
        c.parts[k] = rows[i].values[k];
    return c;
}
