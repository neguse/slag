// targets: spirv
// The second operand of OpLoad is a number that the instruction itself holds.
RWStructuredBuffer<uint> result;

[[vk::spirv_instruction(61)]] uint take(inout uint from, inout uint flags);

[shader("compute")]
[numthreads(1, 1, 1)]
void no_number()
{
    uint own = 3;
    uint flags = 2;
    result[0] = take(own, flags);
}
