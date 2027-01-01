interface IAdds { associatedtype U; U add(U a, U b); }
interface ITakes<T> { void take(T x); }

// A constraint cannot bring the member that it names itself.
__generic<T : T.U>
T.U sum(T adder, T.U a, T.U b) { return adder.add(a, b); }
void hand<T : ITakes<T.U>>(T taker) { }
struct Kept<T> where T : T.U { T kept; }

// Another constraint can bring it, even one that stands behind.
T.U known<T : IAdds>(T adder, T.U a) where T : ITakes<T.U> { adder.take(a); return adder.add(a, a); }
T.U later<T>(T adder, T.U a) where T : ITakes<T.U> where T : IAdds { adder.take(a); return adder.add(a, a); }

struct Whole : IAdds, ITakes<int>
{
    typealias U = int;
    int add(int a, int b) { return a + b; }
    void take(int x) { }
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    printf("%d %d %d\n", sum(Whole(), 1, 2), known(Whole(), 3), later(Whole(), 4));
}
