// targets: hlsl
RWStructuredBuffer<int> output;
String reason() { return "too small"; }

[shader("compute")] [numthreads(1, 1, 1)]
void checks()
{
    static_assert(sizeof(int) == 8, reason());
    output[0] = 1;
}
