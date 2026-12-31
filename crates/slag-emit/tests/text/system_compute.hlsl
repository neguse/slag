RWStructuredBuffer<uint> out_0 : register(u0);

[shader("compute")]
[numthreads(4, 2, 1)]
void main_cs(uint3 thread_0 : SV_DispatchThreadID, uint3 group_0 : SV_GroupID, uint3 local_0 : SV_GroupThreadID, uint index_0 : SV_GroupIndex)
{
    out_0[index_0] = ((thread_0 + group_0) * local_0).y;
}
