// targets: spirv
RWStructuredBuffer<uint> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    RayQuery<0> first;
    RayQuery<0> second = spirv_asm { result:$$RayQuery<0> = OpCopyObject $first; };
    result[0] = 1;
}
