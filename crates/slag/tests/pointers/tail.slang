// targets: spirv glsl
// An array without a length at the end of what a pointer points to.

struct Mesh
{
    int count;
    uint64_t data[];
}

struct Packed
{
    uint8_t head;
    uint8_t rest[];
}

uniform Mesh* mesh;
uniform Packed* bytes;
RWStructuredBuffer<uint> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void compute_main(uint3 id : SV_DispatchThreadID)
{
    result[0] = uint(mesh.data[id.x]) + mesh.count;
    result[1] = bytes.rest[id.y];
}
