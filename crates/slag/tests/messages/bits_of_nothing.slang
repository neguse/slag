// targets: spirv hlsl
// A function without a result gives no bits, and no bits make such a result.

RWStructuredBuffer<uint> result;

T with_bits_of<T, U>(U value)
{
    return bit_cast<T>(value);
}

[numthreads(1, 1, 1)]
[shader("compute")]
void main(uint3 id : SV_DispatchThreadID)
{
    bit_cast<void>(id.x);
    with_bits_of<void>(id.y);
    result[0] = bit_cast<uint>(bit_cast<void>(id.x));
}
