// targets: spirv
#define TEN(x) x, x, x, x, x, x, x, x, x, x
#define ALL(x) TEN(TEN(TEN(TEN(x))))
static const uint table[70000] = { ALL(1), ALL(2), ALL(3), ALL(4), ALL(5), ALL(6), ALL(7) };
RWStructuredBuffer<uint> found;

[shader("compute")]
[numthreads(2, 1, 1)]
void look(uint i : SV_DispatchThreadID)
{
    found[i] = table[i];
}
