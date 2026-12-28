// targets: wgsl
RWStructuredBuffer<uint> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void whole_numbers()
{
    int16_t a = int16_t(result[0]);
    result[1] = uint(a);
}
