#lang 2026

typealias Change = functype(int) -> int;

// Whatever way a function type is named, the parameter takes a function.
typealias Give<T> = functype(int) -> T;
typealias GiveAny<T> = Give<T>;
namespace Names { typealias Join = functype(int, int) -> int; }
struct Holder { typealias Own = functype(int) -> int; }
extension Holder { int hold(Own f) { return f(4); } }
int first(Give<int> f) { return f(1); }
int second(GiveAny<int> f) { return f(2); }
int third(Names.Join f) { return f(3, 3); }
int fourth(Holder.Own f) { return Holder().hold(f); }
using namespace Names;
int fifth(Join f) { return f(5, 5); }
int join(int a, int b) { return a * 10 + b; }

int next(int x) { return x + 1; }
int square(int x) { return x * x; }
float halve(float x) { return x / 2; }
T same<T>(T x) { return x; }
T pick<T : IInteger>(T x) { return x; }
T pick<T : IFloat>(T x) { return x * T(10); }

struct Numbers
{
    int factor;
    static int negate(int x) { return -x; }
    __init(Change f, int x) { factor = f(x); }
    int apply(Change f) { return f(factor); }
}

int apply(Change f, int x = 3) { return f(x); }
int both(functype(int) -> int f, functype(int) -> int g, int x) { return apply(f, apply(g, x)); }
int sum(functype(int) -> int f, int n) { return n == 0 ? 0 : f(n) + sum(f, n - 1); }
// Each call is a copy of its own, although the function calls itself.
int turns(functype(int) -> int f, functype(int) -> int g, int n)
{
    if (n == 0) return 0;
    return f(n) - turns(g, f, n - 1);
}
int withDefault(int x, functype(int) -> int f = square) { return f(x); }
T twice<T>(functype(T) -> T f, T x) { return f(f(x)); }
R change<T, R>(functype(T) -> R f, T x) { return f(x); }
int total<each T>(functype(int) -> int f, expand each T x) where T == int
{
    int s = 0;
    expand s += f((int)each x);
    return s;
}

interface IWalk { int walk(functype(int) -> int f); }
struct Three : IWalk { int walk(functype(int) -> int f) { return f(1) + f(2) + f(3); } }
int walkAny<T : IWalk>(T t) { return t.walk(square); }
int walkValue(IWalk t) { return t.walk(next); }

struct Add : IFunc<int, int>
{
    int k;
    int operator()(int x) { return x + k; }
}
struct Counter : IMutatingFunc<int>
{
    int n;
    [mutating] int operator()() { return ++n; }
}
int call<F : IFunc<int, int>>(F f, int x) { return f(x); }
int callValue(IFunc<int, int> f, int x) { return f(x); }
int callTwice<F : IMutatingFunc<int>>(inout F f) { f(); return f(); }

void main()
{
    printf("%d %d %d %d\n", apply(next), apply(square, 4), apply(Numbers.negate, 5), apply(same<int>, 6));
    printf("%d %d %d\n", both(next, square, 3), sum(square, 4), turns(next, square, 3));
    printf("%d %d %d\n", withDefault(5), withDefault(5, next), apply(pick<int>, 8));
    printf("%d %f %f\n", twice(square, 3), twice(halve, 8.0), change(pick<float>, 1.5f));
    let numbers = Numbers(square, 3);
    printf("%d %d\n", numbers.apply(next), total(square, 1, 2, 3));
    printf("%d %d\n", walkAny(Three()), walkValue(Three()));

    // The last assignment before the use counts.
    Change f = next;
    printf("%d ", apply(f));
    f = square;
    let g = f;
    f = next;
    printf("%d %d\n", apply(f), apply(g));

    Add add = { 7 };
    Counter counter = { 1 };
    printf("%d %d %d\n", call(add, 1), callValue(add, 2), callTwice(counter));
    printf("%d %d %d %d %d\n", first(next), second(next), third(join), fourth(next), fifth(join));
}
