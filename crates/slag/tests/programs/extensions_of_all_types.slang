// Extensions that give every type with one interface another one.
interface IHolds { associatedtype Item : IArithmetic; Item item(); static const int size; }
interface ICounts : IHolds { int count(); }
interface INamed : IHolds { int name(); }

// What the constraint promises already needs no answer here.
extension<T : IHolds> T : ICounts { int count() { return size + 1; } }
struct Holder : IHolds { typealias Item = float; static const int size = 4; float v; float item() { return v; } }
T.Item twice<T : ICounts>(T t) { return t.item() + t.item(); }
int countOf<T : ICounts>(T t) { return t.count() * 10 + T.size; }
T.Item itemOf<T : IHolds>(T t) { return t.item(); }

struct Named : INamed { typealias Item = int; static const int size = 2; int item() { return 7; } int name() { return 70; } }

// One of them can build on what another one gives, whatever comes first.
interface ISecond { int second(); }
interface IFirst { int first(); }
interface IZeroth { int zeroth(); }
extension<T : IFirst> T : ISecond { int second() { return first() + 10; } }
extension<T : IZeroth> T : IFirst { int first() { return zeroth() + 100; } }
struct Zeroth : IZeroth { int zeroth() { return 1; } }
int secondOf<T : ISecond>(T t) { return t.second(); }

// What the claims of an interface bring along is there too.
interface IBase { int base(); }
interface IMiddle : IBase { int middle(); }
interface ITop : IMiddle { int top(); }
struct Based : IBase { int base() { return 1; } }
extension<T : IBase> T : ITop { int middle() { return base() + 10; } int top() { return middle() + 100; } }
int middleOf<T : IMiddle>(T t) { return t.base() * 1000 + t.middle(); }
int topOf<T : ITop>(T t) { return middleOf(t) + t.top(); }

// Numbers keep their operators and their derivative.
interface IMore : IDifferentiable { [Differentiable] float more(float x); }
extension<T : IFloat> T : IMore { [Differentiable] float more(float x) { return x * x; } }
struct Change : IDifferentiable { float v; }
extension Change : IMore { [Differentiable] float more(float x) { return x * v; } }
[Differentiable] float withMore(float x) { return x * x + x.more(x); }
[Differentiable] float moreOf<T : IMore>(T t, float x) { return t.more(x) * x; }
[Differentiable] float both(Change c, float x) { return c.v * c.v + c.more(x) + x * x; }
[Differentiable] vector<T, 2> pairOf<T : __BuiltinFloatingPointType>(T x) { return vector<T, 2>(x * x, x); }

void main()
{
    Holder h = { 1.5 };
    printf("%f %d %d %f\n", twice(h), countOf(h), h.count(), itemOf(h));
    Named n = {};
    printf("%d %d %d %d\n", twice(n), countOf(n), n.count(), itemOf(n));
    Zeroth z = {};
    printf("%d %d %d\n", secondOf(z), z.first(), z.second());
    Based b = {};
    printf("%d %d %d\n", middleOf(b), topOf(b), b.top());

    var p = diffPair(3.0);
    bwd_diff(withMore)(p, 1.0);
    printf("%f %f %f\n", p.d, fwd_diff(withMore)(diffPair(3.0, 1.0)).d, (3.0f).more(2.0));
    var t = diffPair(2.0);
    p = diffPair(3.0);
    bwd_diff(moreOf<float>)(t, p, 1.0);
    printf("%f %f\n", p.d, t.d);
    Change c = { 2 };
    var q = diffPair(c);
    p = diffPair(3.0);
    bwd_diff(moreOf<Change>)(q, p, 1.0);
    printf("%f %f\n", p.d, q.d.v);
    q = diffPair(c);
    p = diffPair(3.0);
    bwd_diff(both)(q, p, 1.0);
    printf("%f %f\n", p.d, q.d.v);
    p = diffPair(3.0);
    bwd_diff(pairOf<float>)(p, float2(1.0, 1.0));
    printf("%f\n", p.d);
}
