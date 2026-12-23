// targets: spirv glsl wgsl
// The one place where WGSL has arrays whose length the host sets.

[SpecializationConstant] const int COUNT = 4;
[SpecializationConstant] const bool HAS_MANY = true;

groupshared float values[COUNT];
groupshared int sums[COUNT * 2 + COUNT % 3];
groupshared uint2 pairs[HAS_MANY ? COUNT : 2][3];

RWStructuredBuffer<float> written;

float read(int i) { return values[i]; }
void add(inout float x) { x += 1; }

[shader("compute")]
[numthreads(4, 1, 1)]
void main(uint nr : SV_GroupIndex)
{
    values[nr] = nr;
    add(values[nr]);
    sums[nr] = 2;
    pairs[nr][1].y = nr;
    GroupMemoryBarrierWithGroupSync();
    written[nr] = read(nr) + sums[0] + pairs[nr][1].y;
}
