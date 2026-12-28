// targets: wgsl
static uint seen[70000];

struct Block
{
    float parts[65536];
};
StructuredBuffer<Block> blocks;
RWStructuredBuffer<float> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void count(uint3 id : SV_DispatchThreadID)
{
    seen[id.x % 70000] += 1;
    result[id.x] = seen[id.y % 70000];
}

[shader("compute")]
[numthreads(1, 1, 1)]
void look(uint3 id : SV_DispatchThreadID)
{
    result[id.x] = blocks[id.y].parts[id.z & 65535];
}
