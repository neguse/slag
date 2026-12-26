// targets: glsl spirv-1.3
// capabilities: spvGroupNonUniformQuad
// Without SPIR-V 1.5 the number of a thread has to be known, so a shader that calculates it reads all four and chooses.
StructuredBuffer<float2x2> turns;
StructuredBuffer<int> chosen;
RWStructuredBuffer<float2> results;

[shader("compute")]
[numthreads(8, 8, 1)]
void look(uint thread : SV_GroupIndex)
{
    float2x2 corner = QuadReadLaneAt(turns[thread], 3);
    results[thread] = QuadReadLaneAt(corner[0], chosen[thread]);
}
