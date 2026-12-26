// targets: hlsl metal-3.0 glsl spirv
// A product with weights in memory, and sums there, which each language makes in a way of its own.

import slang.neural;

typealias Address = BindlessAddress<float>;

uniform RWStructuredBuffer<float>.Handle numbers;

[shader("compute")]
[numthreads(1, 1, 1)]
void computeMain(uint id : SV_DispatchThreadID)
{
    let address = Address(numbers);
    let input = InlineVector<float, 2>(float(id));
    let output = input.linearTransform<Address, LinearLayout, InlineVector<float, 1>>(address, address.getOffset(2));
    address.atomicAdd(id, output[0]);
}
