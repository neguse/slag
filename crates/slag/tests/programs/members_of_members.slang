// The same associated type of an interface that two constraints lead to, and associated types of associated types.
interface IMask { bool all(); }
extension bool : IMask { bool all() { return this; } }
interface IShaped { associatedtype Mask : IMask; associatedtype Scalar; }
interface IOrdered : IShaped { Mask less(This other); }
interface INumber : IShaped { This minus(This other); }
extension float : IOrdered, INumber
{
    typealias Mask = bool;
    typealias Scalar = float;
    bool less(float other) { return this < other; }
    float minus(float other) { return this - other; }
}
bool every<M : IMask>(M mask) { return mask.all(); }
bool near<T : INumber & IOrdered>(T a, T b, T by) { return every(a.minus(b).less(by)); }
T.Mask compared<T : INumber & IOrdered>(T a, T b) { return a.less(b); }
Optional<T.Mask> perhaps<T : IOrdered & INumber>(T a, T b) { return compared(a, b); }

// The same with interfaces that inherit it.
interface ILast : INumber, IOrdered {}
extension float : ILast {}
T.Mask compared_last<T : ILast>(T a, T b) { return a.less(b); }

// `T.Scalar` and `T.Whole.Scalar` are made in different ways.
interface IFromInt { __init(int n, bool inner); }
interface IFromFloat { __init(float x, int outer); }
struct Outer : IFromFloat { float x; __init(float x, int outer) { this.x = x; } }
struct Inner : IFromInt { int n; __init(int n, bool inner) { this.n = n; } }
interface ISplit : IShaped
{
    __constraint Scalar : IFromFloat;
    associatedtype Whole : IShaped;
    __constraint Whole.Scalar : IFromInt;
}
struct Part : IShaped { typealias Mask = bool; typealias Scalar = Inner; }
struct Both : ISplit { typealias Mask = bool; typealias Scalar = Outer; typealias Whole = Part; }
T.Scalar outer<T : ISplit>(float x) { return T.Scalar(x, 1); }
T.Whole.Scalar inner<T : ISplit>(int n) { return T.Whole.Scalar(n, true); }

// A constraint repeats, or says more about, what the interface promises about its member.
interface ILink { associatedtype Next : ILink; int value(); }
interface ILongLink : ILink {}
struct Link : ILongLink { typealias Next = Link; int n; int value() { return n; } }
int second<T : ILink>(T.Next.Next x) { return x.value(); }
int repeated<T : ILink>(T.Next.Next x) where T.Next : ILink { T.Next.Next y = x; return second<T>(y); }
T.Next.Next passed<T : ILink>(T.Next.Next x) where T.Next : ILongLink { return x; }
int narrowed<T : ILink>(T.Next.Next x) where T.Next : ILongLink { return second<T>(passed<T>(x)); }

void main()
{
    printf("%d %d\n", near(1.5, 1.0, 1.0), near(3.5, 1.0, 1.0));
    printf("%d %d\n", compared(1.0, 2.0), perhaps(2.0, 1.0).value);
    printf("%d %d\n", compared_last(1.0, 2.0), compared_last(2.0, 1.0));
    printf("%g %d\n", outer<Both>(2.5).x, inner<Both>(7).n);
    Link link = { 5 };
    printf("%d %d\n", repeated<Link>(link), narrowed<Link>(link));
}
