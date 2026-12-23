// targets: spirv glsl
// Clocks, and programs that end themselves.

RWStructuredBuffer<uint> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void run(uint3 id : SV_DispatchThreadID)
{
    uint2 start = getRealtimeClock();
    uint64_t own = clockARB();
    if (id.x > 4)
        abort("too far: %u %d %f", id.x, id.y > 2, float2(id.yz));
    result[id.x] = clock2x32ARB().x - uint(own) + getRealtimeClockLow() - start.x;
}
