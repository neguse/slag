// Constraints that need not hold, and code that only runs when they do.
interface IThing { int thing(); [mutating] void bump(); static int kind(); associatedtype Part; Part part(); }
interface IOther { int other(); }
struct A : IThing { int v; int thing() { return v; } [mutating] void bump() { v++; } static int kind() { return 7; } typealias Part = float; float part() { return v + 0.5; } }
struct B : IThing, IOther { int v; int thing() { return v * 10; } [mutating] void bump() { v += 5; } static int kind() { return 8; } typealias Part = int; int part() { return v; } int other() { return -v; } }
struct C { int v; }
int need<T : IThing>(T t) { return t.thing() + T.kind(); }
int inner<T>(T t) where optional T : IThing { if (T is IThing) return need(t); return -1; }
int outer<T>(inout T t) where optional T : IThing where optional T : IOther
{
    int r = inner(t);
    if (T is IThing)
    {
        t.bump();
        T copy = t;
        copy.bump();
        let p = copy.part();
        r = r * 100 + need(copy);
        if (T is IOther) r = r * 100 + t.other();
        else r += 1;
    }
    else if (T is IOther) r = 1000;
    return r;
}
struct Both<T, U> where optional T : IThing where optional U : IThing
{
    T t; U u;
    int run() { int r = 0; if (T is IThing) { r += t.thing(); if (U is IThing) r += u.thing() * 100; } return r; }
    int one<V>(V v) where optional V : IOther { if (V is IOther) return v.other(); return run(); }
}
typealias Twice<T> = Both<T, T>;
typealias First<T> = Both<T, C>;
int by_value<T>(T t) where optional T : IThing { if (t is IThing) return t.thing(); return -2; }

void main()
{
    A a = { 1 }; B b = { 2 }; C c = { 3 };
    printf("%d %d %d\n", inner(a), inner(b), inner(c));
    printf("%d %d %d\n", outer(a), outer(b), outer(c));
    printf("%d %d\n", a.v, b.v);
    Both<A, B> ab = { a, b }; Twice<B> bb = { b, b }; First<A> ac = { a, c };
    printf("%d %d %d\n", ab.run(), bb.run(), ac.run());
    printf("%d %d %d\n", ab.one(b), bb.one(a), ac.one(c));
    printf("%d %d %d\n", by_value(a), by_value(c), by_value(3.5));
    IThing i = b;
    printf("%d\n", inner(i));
}
