// targets: hlsl
RWStructuredBuffer<int> output;

Optional<int> nothing() { return none; }

[shader("compute")] [numthreads(1, 1, 1)]
void reads()
{
    Optional<int> empty = none;
    output[0] = empty.value;
}
