// The number has the type of its expression, so this one is not negative, and is too large.
[anyValueSize(3000000000)]
interface ILarge { int get(); }
[anyValueSize(1u - 4)]
interface IUnsigned { int get(); }
// Only the lower 32 bits count.
[anyValueSize(-4294967288)]
interface IBeyond { int get(); }
[anyValueSize(-3000000000)]
interface IIgnored { int get(); }
// Nothing fits into it, which nobody notices before a value is made.
[anyValueSize(-1)]
interface INothing { int get(); }
struct One : IBeyond, IIgnored, INothing { int a; int get() { return a; } }

RWStructuredBuffer<int> result;
[shader("compute")]
[numthreads(1, 1, 1)]
void run(uint i : SV_GroupIndex)
{
    IBeyond b = One(i);
    IIgnored g = One(i);
    result[0] = b.get() + g.get();
}
