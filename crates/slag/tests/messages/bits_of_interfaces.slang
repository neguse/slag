// targets: hlsl
interface IValue { int get(); }
struct Number : IValue { int x; int get() { return x; } }
RWStructuredBuffer<int> output;

[shader("compute")] [numthreads(1, 1, 1)]
void casts(uint3 id : SV_DispatchThreadID)
{
    Number number = { int(id.x) };
    IValue value = bit_cast<IValue>(number);
    output[0] = value.get();
}
