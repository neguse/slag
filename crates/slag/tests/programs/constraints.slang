// What interfaces promise about their associated types, and types that are equal because a constraint says so.
interface IValue { int get(); }
interface ILast { int last(); }
interface INode : IValue { associatedtype Next : INode; Next next(); }
interface IHolder { associatedtype Node : INode; Node node(); }
interface IOuter { associatedtype Holder : IHolder; Holder holder(); }
interface IRing : IOuter
{
    __constraint Holder.Node : ILast;
    __constraint Holder.Node == Holder.Node.Next;
}
struct N : INode, ILast
{
    int n;
    typealias Next = N;
    int get() { return n; }
    N next() { N m; m.n = n + 1; return m; }
    int last() { return n * 100; }
}
struct H : IHolder { typealias Node = N; N node() { N m; m.n = 5; return m; } }
struct R : IRing { typealias Holder = H; H holder() { H h; return h; } }
T.Holder.Node step<T : IRing>(T t) { return t.holder().node().next(); }
int far<T : IRing>(T t) { return t.holder().node().last(); }
int same<A : IValue, B>(A a, B b) where B == A { return a.get() + b.get(); }
interface ITweak { int tweak(int by); int twist(int by); static const This first; }
struct Base { int a; int tweak(int by) { return by ^ a; } }
struct Derived : Base, ITweak { int b; int twist(int by) { return by + b; } static const This first = This(8, 2); }
int both<T : ITweak>(T t, int by) { return t.twist(t.tweak(by)); }
T first<T : ITweak>() { return T.first; }
int fits<T>(T x) where optional T == int { return sizeof(T); }
void main()
{
    R r;
    printf("%d %d\n", step(r).get(), far(r));
    N a; a.n = 1;
    N b; b.n = 2;
    printf("%d\n", same(a, b));
    Derived d; d.a = 6; d.b = 100;
    printf("%d %d\n", both(d, 3), first<Derived>().a);
    printf("%d %d\n", fits(1), fits(int2(1)));
}
