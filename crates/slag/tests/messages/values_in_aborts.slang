struct Pair
{
    uint a;
    uint b;
}

RWStructuredBuffer<uint> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void check(uint3 id : SV_DispatchThreadID)
{
    Pair p = { id.x, id.y };
    abort("at %u", p);
}
