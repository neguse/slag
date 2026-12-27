RWStructuredBuffer<int64_t> large_0 : register(u0);

RWStructuredBuffer<uint64_t2> pairs_0 : register(u1);

struct GlobalParams_0
{
    int kind_0;
    float2 at_0;
};

cbuffer globalParams_0 : register(b0)
{
    GlobalParams_0 globalParams_0;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void run(uint3 id_0 : SV_DispatchThreadID)
{
    printf("start\n");
    printf("%d %u %x %c, 100%%", globalParams_0.kind_0, globalParams_0.kind_0 == 1L, 1L, globalParams_0.kind_0);
    int16_t _S1 = int16_t(globalParams_0.kind_0);
    printf("%5.2f %e|%-8d|%d", globalParams_0.at_0.x, half(globalParams_0.at_0.y), globalParams_0.kind_0, _S1);
    printf("%ld %ld %ld %lx", large_0[int(0)], large_0[1L], large_0[2L], large_0[3L]);
    printf("%v2lu %v2lu", pairs_0[int(0)], pairs_0[1L]);
    printf("%v3u %v3d %v2f %1.3v2f", id_0, id_0, globalParams_0.at_0, half2(globalParams_0.at_0));
    printf("%v2d %v2x", globalParams_0.at_0 > 1.0f, (int2)globalParams_0.kind_0);
    printf("%v2d %v2x", (int16_t2)_S1, (int16_t2)_S1);
    printf("%d %f", globalParams_0.kind_0, globalParams_0.at_0.x);
    printf("kind is %d\n", globalParams_0.kind_0);
    printf("100%% is %d\n", int(uint(globalParams_0.kind_0) + 1U));
    printf("same");
}
