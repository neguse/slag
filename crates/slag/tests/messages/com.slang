// A [COM] interface is a pointer whose uses are counted, so its bits cannot be copied into the value of another interface.
[COM("A4D07E52-6B19-4C3F-8E7A-1D5B9F02C6E8")] interface ICounter { int next(); }
interface IValue { int get(); }
struct Counted : IValue { ICounter c; int get() { return c.next(); } }
struct Plain : IValue { int v; int get() { return v; } }
RWStructuredBuffer<int> output;
int use(IValue v) { return v.get(); }

[shader("compute")] [numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID, uniform ICounter counter)
{
    IValue v = Counted(counter);
    if (id.x > 0) v = Plain(1);
    output[0] = use(v);
}
