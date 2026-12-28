// targets: hlsl
// The compiler for HLSL gives a struct of this kind a size that its largest number divides. Every use of the buffer has the same mistake.

struct Odd { bool on; float3x3 turn; half part; }
StructuredBuffer<Odd> from;
RWStructuredBuffer<Odd> to;

[shader("compute")]
[numthreads(1, 1, 1)]
void copies(uint3 id : SV_DispatchThreadID)
{
    Odd odd = from[id.x];
    to[id.x] = odd;
    to[id.y] = odd;
}
