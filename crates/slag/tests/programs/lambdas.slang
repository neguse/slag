#lang 2026

struct Point { int x; int y; int sum() { return x + y; } }

int apply(IFunc<int, int> f, int x) { return f(x); }
int applyAny<F : IFunc<int, int>>(F f, int x) { return f(x); }
int applyFunction(functype(int) -> int f, int x) { return f(x); }
float combine(functype(int, int) -> float f) { return f(2, 3) + 10.0; }
TResult start<TResult, F : IFunc<TResult, int>>(F f) { return f(0); }
vector<float, N> make<let N : int>(functype() -> vector<float, N> f) { return f(); }
IFunc<float, float> line(int c) { return (float x) => x * 2 + c; }

struct Three : IFunc<vector<float, 1>> { vector<float, 1> operator()() { return 3.0; } }

struct Scale
{
    int factor;
    int run(int x) { let f = (int y) => y * factor + this.factor; return f(x); }
}
extension Scale { int twice() { return (() => this.factor * 2)(); } }

// What a default takes with it is the object of the type that uses it.
interface IValue { int value(); int doubled() { let f = () => this.value() * 2; return f(); } }
struct Seven : IValue { int value() { return 7; } }
int doubledOf<T : IValue>(T v) { return v.doubled(); }

struct Offset<let base : int> { static int next = (() => base + 1)(); }

int product<T : IInteger>(T a, int x) { let f = (int y) => a.toInt() * y; return applyAny(f, x); }
int total<each T>(expand each T t) where T == int
{
    let f = (int k) => { int s = 0; expand s += (each t) * k; return s; };
    return f(10);
}

static int calls = 0;

void main()
{
    int c = 5;
    let add = (int x, int y) => x + y + c;
    // The lambda has a copy from before.
    c = 100;
    printf("%d %d\n", add(3, 4), c);
    printf("%d %d %d\n", apply((int x) => x * c, 2), applyAny((int x) => x - c, 2), applyFunction((int x) => x * x, 7));
    printf("%f %f\n", combine((int x, int y) => x + y), line(2)(3.0));
    printf("%d %f %f %f\n", start((int x) => Point(3, 4)).sum(), make(() => 2).x, make(() => float2(1, 5)).y, make(Three()).x);

    Scale s = { 3 };
    printf("%d %d %d %d\n", s.run(2), s.twice(), doubledOf(Seven()), Offset<3>.next);
    printf("%d %d\n", product(6, 7), total(1, 2, 3));

    let choose = (int x) => { if (x > 2) return x * c; else return x + c; };
    let find = (int x) => { for (int i = 0; i < 5; i++) { if (i == x) return i * 10; } return -1; };
    printf("%d %d %d %d\n", choose(1), choose(3), find(4), find(9));

    let outer = (int x) => { let inner = (int y) => y + x + c; return inner(1) + inner(2); };
    printf("%d %d\n", outer(3), apply((int x) => apply((int y) => y * x + c, 10), 3));

    // Variables outside of functions are no copies.
    let count = () => { calls += 1; };
    count();
    count();
    int sum = 0;
    for (int i = 0; i < 3; i++) { let f = (int x) => x * i; sum += f(10); }
    printf("%d %d\n", calls, sum);

    let own = (int x) => { x += 1; return x; };
    int items[3] = { 1, 2, 3 };
    let item = (int i) => items[i];
    items[1] = 9;
    printf("%d %d %d\n", own(1), item(1), items[1]);
}
