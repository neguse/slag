RWStructuredBuffer<uint> result_0 : register(u0);

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id_0 : SV_DispatchThreadID)
{
    uint x_0 = id_0.x + 10U;
    result_0[int(0)] = x_0;
    result_0[1L] = x_0;
}
