// Several declarations say how one type conforms to an interface. The nearest one counts, wherever the question is asked.
interface INumber { int number(); int twice() { return number() * 2; } }
interface IOther : INumber { int other(); }
interface IFurther : IOther { int further(); }
interface IMarked { int marked(); }
interface INoted { int noted(); }
extension<T : IMarked> T : INumber { int number() { return 7; } }
extension<T : INoted> T : INumber { int number() { return 8; } }

int numberOf<T : INumber>(T t) { return t.number(); }
int twiceOf<T : INumber>(T t) { return t.twice(); }
int otherOf<T : IOther>(T t) { return t.number() * 100 + t.other(); }
int furtherOf<T : IFurther>(T t) { return t.number() * 100 + t.other(); }
int throughOther<T : IOther>(T t) { return numberOf(t); }
int throughMark<T : IMarked>(T t) { return numberOf(t); }
int throughNote<T : INoted>(T t) { return numberOf(t); }

// What a type itself claims goes before an extension that is as far away, and an extension of the type before one of all types.
struct Own : IOther, IMarked { int number() { return 1; } int other() { return 10; } int marked() { return 100; } }
struct Extended : IOther { int number() { return 1; } int other() { return 10; } }
extension Extended : INumber { int number() { return 2; } }
struct Beside : IMarked { int marked() { return 100; } }
extension Beside : INumber { int number() { return 3; } }
struct Itself : INumber { int number() { return 1; } }
extension Itself : INumber { int number() { return 2; } }

// Every interface on the way is a step, and so is an extension.
struct Far : IFurther { int number() { return 1; } int other() { return 10; } int further() { return 100; } }
extension Far : INumber { int number() { return 2; } }
struct Farther<T> : IFurther { T t; int number() { return 1; } int other() { return 10; } int further() { return 100; } }
extension<T> Farther<T> : IOther { int number() { return 3; } int other() { return 30; } }
struct FromBoth : IMarked { int marked() { return 100; } }
extension FromBoth : IOther { int number() { return 4; } int other() { return 40; } }

// Of extensions of one type the first one counts, unless another one is nearer.
struct Twice { int v; }
extension Twice : IOther { int number() { return 1; } int other() { return 10; } }
extension Twice : IOther { int number() { return 2; } int other() { return 20; } }
struct Nearer { int v; }
extension Nearer : IOther { int number() { return 1; } int other() { return 10; } }
extension Nearer : INumber { int number() { return 2; } }

// Of extensions of all types the one counts whose interface the type has first.
struct Marked : IMarked, INoted { int marked() { return 100; } int noted() { return 200; } }
struct Noted : INoted, IMarked { int marked() { return 100; } int noted() { return 200; } }

// All that an interface asks for comes from the same claim.
interface IRich { associatedtype Part; Part part(); static const int size; property int kept { get; set; } __subscript(int i) -> int { get; } }
interface IRicher : IRich { int more(); }
struct Rich : IRicher, IMarked
{
    int v;
    typealias Part = int;
    int part() { return 7; }
    static const int size = 5;
    property int kept { get { return v; } set { v = newValue; } }
    __subscript(int i) -> int { get { return v + i; } }
    int more() { return 1; }
    int marked() { return 100; }
}
extension<T : IMarked> T : IRich
{
    typealias Part = float;
    float part() { return 8.5; }
    static const int size = 6;
    property int kept { get { return marked() + 1; } set { } }
    __subscript(int i) -> int { get { return marked() + i; } }
}
extension Extended : IRich
{
    typealias Part = float2;
    float2 part() { return float2(1, 2); }
    static const int size = 9;
    property int kept { get { return 9; } set { } }
    __subscript(int i) -> int { get { return 90 + i; } }
}
T.Part partOf<T : IRich>(T t) { return t.part(); }
int richOf<T : IRich>(inout T t) { t.kept = 2; return t.kept * 10000 + T.size * 1000 + t[3]; }
int richerOf<T : IRicher>(inout T t) { t.kept = 3; return t.kept * 10000 + T.size * 1000 + t[3]; }

// Derivatives too belong to one claim.
interface IGrows : IDifferentiable { [Differentiable] float grow(float x); }
struct Change : IDifferentiable
{
    float v;
    typealias Differential = Change;
    [Differentiable] static Change dzero() { return { 0 }; }
    [Differentiable] static Change dadd(Change a, Change b) { return { a.v + b.v }; }
}
struct Size : IDifferentiable
{
    [DerivativeMember(Change.v)] float v;
    no_diff float k;
    typealias Differential = Change;
    [Differentiable] static Change dzero() { return { 0 }; }
    [Differentiable] static Change dadd(Change a, Change b) { return { a.v + b.v }; }
}
extension Size : IGrows { [Differentiable] float grow(float x) { return x * v; } }
[Differentiable] float grown(Size s, float x) { return s.v * s.v * s.k + s.grow(x); }
[Differentiable] float grownBy<T : IGrows>(T t, float x) { return t.grow(x) * x; }

void main()
{
    Own own = {};
    printf("%d %d %d %d\n", numberOf(own), otherOf(own), throughMark(own), twiceOf(own));
    Extended extended = {};
    printf("%d %d %d\n", numberOf(extended), otherOf(extended), throughOther(extended));
    Beside beside = {};
    printf("%d %d\n", numberOf(beside), throughMark(beside));
    Itself itself = {};
    printf("%d\n", numberOf(itself));

    Far far = {};
    printf("%d %d %d %d\n", numberOf(far), otherOf(far), furtherOf(far), throughOther(far));
    Farther<int> farther = {};
    printf("%d %d %d %d\n", numberOf(farther), otherOf(farther), furtherOf(farther), throughOther(farther));
    FromBoth fromBoth = {};
    printf("%d %d %d\n", numberOf(fromBoth), otherOf(fromBoth), throughMark(fromBoth));

    Twice first = {};
    printf("%d %d\n", numberOf(first), otherOf(first));
    Nearer nearer = {};
    printf("%d %d %d\n", numberOf(nearer), otherOf(nearer), throughOther(nearer));

    Marked marked = {};
    printf("%d %d %d\n", numberOf(marked), throughMark(marked), throughNote(marked));
    Noted noted = {};
    printf("%d %d %d\n", numberOf(noted), throughMark(noted), throughNote(noted));

    Rich rich = {};
    printf("%d ", richOf(rich));
    printf("%d %d\n", richerOf(rich), partOf(rich));
    printf("%d %f\n", richOf(beside), partOf(beside));
    printf("%d %f\n", richOf(extended), partOf(extended).y);

    Size size = { 2, 5 };
    var q = diffPair(size);
    var p = diffPair(3.0);
    bwd_diff(grown)(q, p, 1.0);
    printf("%f %f\n", p.d, q.d.v);
    q = diffPair(size);
    p = diffPair(3.0);
    bwd_diff(grownBy<Size>)(q, p, 1.0);
    printf("%f %f\n", p.d, q.d.v);
}
