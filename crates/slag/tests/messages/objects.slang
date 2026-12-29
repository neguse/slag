// Mistakes with values of interfaces that show only when all types are known.
interface INobody { int get(); }
[Specialize] interface IKnown { int get(); }
[anyValueSize(4)] interface ISmall { int get(); }
interface IHandle { float get(); }

struct A : IKnown, ISmall { int x; int get() { return x; } }
struct B : IKnown, ISmall { int x; int y; int get() { return x + y; } }
struct T1 : IHandle { Texture2D t; float get() { return t.Load(int3(0)).x; } }
struct T2 : IHandle { float v; float get() { return v; } }

// The program asks for this type, so the host can make such values. What is inside of them comes from the host as well.
interface IOuter { int get(); }
interface IPart { int get(); }
struct Outer : IOuter { Optional<IPart> part; int get() { return 0; } }

StructuredBuffer<INobody> nobody;
StructuredBuffer<IOuter> outers;
Texture2D image;
RWStructuredBuffer<float> output;

IKnown known(int i) { if (i == 0) return A(1); return B(1, 2); }
ISmall small(int i) { if (i == 0) return A(1); return B(1, 2); }
IHandle handle(int i) { if (i == 0) return T1(image); return T2(1); }
void shared(__constref IKnown k) { }

[shader("compute")] [numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    int n = int(id.x);
    output[0] = nobody[n].get();
    output[1] = known(n).get();
    output[2] = small(n).get();
    output[3] = handle(n).get();
    IKnown unset;
    output[4] = unset.get();
    shared(known(n));
    if (let outer = outers[n] as Outer)
        if (let part = outer.part) output[5] = part.get();
}
