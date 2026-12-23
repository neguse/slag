#lang 2026

interface IShape { associatedtype Data; Data data(); int size(Data d); }
IShape shape();

int apply(functype(int) -> int f) { return f(1); }
int applyAny<F : IFunc<int, int>>(F f) { return f(1); }
vector<float, N> make<let N : int>(functype() -> vector<float, N> f) { return f(); }
int choose<T>(functype(T) -> T f, T x) { return 1; }

struct Lock { Atomic<int> count; }

int sum<each T>(expand each T t) where T == int
{
    int s = 0;
    expand s += ((int k) => k * each t)(1);
    return s;
}

void test(inout Lock lock)
{
    int c = 1;

    // A lambda works with copies.
    let change = (int x) => { c = x; };
    let atomic = () => { lock.count.add(1); };

    // All results have one type.
    let mixed = (int x) => { if (x > 0) return 1; return 2.5; };
    let empty = (int x) => { if (x > 0) return; return x; };

    // A function has nothing with it.
    apply((int x) => x + c);
    apply((float x) => 1);
    apply(() => 1);
    applyAny((int x) => float2(1, 2));
    make(() => Point());
    choose((int x) => x, 1.5);

    // The type of `d` is that of the value inside.
    let s = shape();
    let d = s.data();
    let size = () => s.size(d);
    let data = () => shape().data();

    let f = (int x) => x;
    f(1, 2);
    f("text");
    let again = (int n) => again(n - 1);
    break;
    for (;;) { let stop = () => { break; }; }
}
struct Point { int x; }
