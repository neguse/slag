// targets: metal wgsl
// Nothing is wrong with the generic functions themselves. Only the types that the shader gives them have no end.
interface IStep { associatedtype Next; }
struct Wrap<T : IStep> { T.Next next; int y; }
struct Loop : IStep { typedef Wrap<Loop> Next; int x; }
int size<T : IStep>() { return sizeof(Wrap<T>); }

interface IMake { static int make(int n); }
struct End : IMake { static int make(int n) { return n; } }
struct Pair<T : IMake> : IMake { static int make(int n) { return T.make(n) + 1; } }
int grown<T : IMake>(int n)
{
    if (n == 0)
        return T.make(0);
    return grown<Pair<T>>(n - 1);
}

RWStructuredBuffer<int> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void sizes() { result[0] = size<Loop>(); }

[shader("compute")]
[numthreads(1, 1, 1)]
void calls() { result[0] = grown<End>(3); }
