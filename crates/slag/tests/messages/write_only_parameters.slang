// What the words before a parameter of the module forbid.
writeonly RWStructuredBuffer<uint> results;
writeonly uniform uint nobody;
readonly uniform uint fixed_one;
readonly cbuffer Settings { uint value; }
RWStructuredBuffer<uint> output;

[shader("compute")] [numthreads(1, 1, 1)]
void main()
{
    RWStructuredBuffer<uint> copy = results;
    output[0] = nobody;
    fixed_one = 1;
    value = 2;
    results[0] = value + fixed_one;
}
