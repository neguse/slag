#lang 2026
interface I { associatedtype R; int with(R r); }
struct A : I { typealias R = int; int v; int with(int r) { return r + v; } }
struct B : I { typealias R = float; int v; int with(float r) { return int(r) * v; } }
struct C { int v; int with(int r) { return r; } }

// Each element has an associated type of its own.
int of_packs<each T : I>(expand each T t)
{
    int s = 0;
    expand s += (each t).with(1);
    return s;
}
int of_tuples(A a, B b)
{
    int s = 0;
    let t = makeTuple(a, b);
    expand s += (each t).with(1);
    return s;
}

// All elements have only what an interface of all of them promises.
int of_fields(A a, B b)
{
    int s = 0;
    let t = makeTuple(a, b);
    expand s += (each t).v;
    return s;
}
int of_some(A a, C c)
{
    int s = 0;
    let t = makeTuple(a, c);
    expand s += (each t).with(1);
    return s;
}

// A constraint on a pack holds for each of its elements.
int of_types_without_constraints<each T>(expand each T t)
{
    int s = 0;
    expand s += (each t).with(1);
    return s;
}
