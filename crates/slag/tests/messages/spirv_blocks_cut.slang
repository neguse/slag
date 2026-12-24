// targets: spirv
RWStructuredBuffer<uint4> output;

[shader("compute")] [numthreads(1, 1, 1)]
void cuts(uint3 id : SV_DispatchThreadID)
{
    output[0] = spirv_asm { __truncate $$uint4 result $$uint3 $id; };
}
