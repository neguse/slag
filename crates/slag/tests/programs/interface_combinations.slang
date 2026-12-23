// `A & B` is an interface like others: a constraint, a base, another name, and the type of a value.
interface A { int a(); }
interface B { int b(); }
interface C { associatedtype T : A; T c(); }
typealias IBoth = A & B;
typealias IAll = IBoth & C;
struct S : IBoth { int v; int a() { return v; } int b() { return v * 2; } }
struct U : IAll { typealias T = S; int v; int a() { return v; } int b() { return v * 3; } S c() { return { v + 1 }; } }
interface D : IBoth { int d() { return a() + b(); } }
struct V : D { int a() { return 5; } int b() { return 6; } }
int sum<T : IBoth>(T t) { return t.a() + t.b(); }
int mul<T>(T t) where T : B & A { return t.a() * t.b(); }
int swap<T>(T t) where T : B, A { return sum(t) + mul(t); }
int all<T : IAll>(T t) { return sum(t) + mul(t) + t.c().a() + sum2(t); }
int sum2<T : A & C>(T t) { return t.c().a() * 100 + t.a() * 1000; }
struct W<T : IBoth> { T t; int get() { return sum(t); } }
int g(A x) { return x.a(); }
int gg<T : IBoth>(T x) { return g(x); }

namespace values
{
interface A { int a(); }
interface B { associatedtype T : A; int b(); T t(); [mutating] void inc(); static int id(); }
typealias IBoth = A & B;
struct S : A, B { typealias T = This; int v; int a() { return v; } int b() { return v * 2; } This t() { return { v + 10 }; } [mutating] void inc() { v++; } static int id() { return 1; } }
struct U : IBoth { typealias T = S; int v; float w; int a() { return v; } int b() { return v * 3 + int(w); } S t() { return { v + 20 }; } [mutating] void inc() { v += 5; w += 1; } static int id() { return 2; } }
struct N : A { int a() { return 77; } }
IBoth pick(int i) { if (i == 0) return S(3); return U(4, 1.5); }
int sum<T : IBoth>(T t) { return t.a() + t.b() + T::id() * 1000; }
int one(A a) { return a.a(); }
int two(A & B x) { return x.a() * x.b(); }
int three(B & A x) { return x.a() - x.b(); }
struct Keep { IBoth first; Optional<IBoth> second; }
void run()
{
    for (int i = 0; i < 2; i++)
    {
        IBoth x = pick(i);
        x.inc();
        printf("%d %d %d ", x.a(), x.b(), x.t().a());
        printf("%d %d %d %d ", sum(x), one(x), two(x), three(x));
        A a = x;
        printf("%d %d %d\n", a.a(), int(a is S), int(a is U));
        Keep k = { x, none };
        if (i == 1) k.second = x;
        k.first.inc();
        printf("%d %d\n", k.first.a(), k.second.hasValue ? k.second.value.b() : -1);
    }
    A n = N();
    printf("%d\n", n.a());
}
}

void main()
{
    S s = { 3 };
    U u = { 4 };
    V v = {};
    printf("%d %d %d %d\n", sum(s), mul(s), swap(s), sum(u));
    printf("%d %d\n", all(u), sum2(u));
    printf("%d %d %d\n", sum(v), mul(v), v.d());
    W<U> w = { u };
    printf("%d %d %d\n", w.get(), gg(u), int(S is IBoth));
    values::run();
}
