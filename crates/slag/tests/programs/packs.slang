#lang 2026

int id(int x) { printf("id %d\n", x); return x; }
void one(uint a) { printf("one %u\n", a); }
void two(int a, int b) { printf("two %d %d\n", a, b); }
void three(int a, int b, int c) { printf("three %d %d %d\n", a, b, c); }
int both(int a, float b) { printf("%d %g\n", a, b); return a; }
int count<each T>(expand each T a) { return countof(T); }
int counts<each T, each U>(expand each T a, expand each U b) { return countof(T) * 10 + countof(U); }

struct S { int a; int b; }
struct W<T> { T v; }
interface I { int get(); }
struct A : I { int x; int get() { return x; } }
struct B : I { float x; int get() { return int(x) * 10; } }

// Elements in calls, lists and tuples.
void inPlaces()
{
    let t = makeTuple(1, 2);
    two(expand each t);
    three(expand each t, 9);
    three(9, expand id(each t));
    printf("%d %d\n", count(1, expand each t, 3), count(t, expand each t));
    let more = (expand each t, 6);
    printf("%d %d %d\n", countof(more), more._1, more._2);
    let v = int2(expand each t);
    S s = { expand each t };
    printf("%d %d\n", v.y, s.b);
    three(id(7), expand id(each t));
}

// The elements are computed in order, and the pack itself for each of them again.
Tuple<int, int> pair() { printf("pair\n"); return makeTuple(3, 4); }
expand each T back<each T>(expand each T a) { printf("back\n"); return a; }
void inOrder<each T>(expand each T a) where T == int
{
    expand printf("%d\n", each back(a));
    expand printf("%d\n", each pair());
    expand printf("%d\n", each a), printf("next\n");
}

// Several packs at once. The first one says how often.
void together<each T, each U>(Tuple<expand each T> a, Tuple<expand each U> b) where T == int where U == float
{
    expand both(each a, each b);
}

// A pack has the methods and members that a constraint gives to its elements.
int sum<each T : I>(expand each T a)
{
    int s = 0;
    expand s += (int)(each a).get();
    let t = makeTuple(a);
    expand s += (int)(each t).get();
    return s;
}

// Where the types of the elements are known, they have the methods of the interfaces that all of them conform to.
int sumOfKnown(A a, B b)
{
    let t = makeTuple(a, b);
    int s = 0;
    expand s = s * 100 + (each t).get();
    return s;
}

// Packs as variables, and packs that are given on.
void kept<each T>(expand each T a) where T == int
{
    let same = a;
    var twice = expand (each a) * 2;
    expand printf("%d %d\n", each same, each twice);
    let boxed = expand S(each a, 5);
    expand printf("%d\n", (each boxed).a);
    printf("%d %d\n", counts(expand each a, expand each a), counts(1, 2));
    printf("%d\n", count(1, expand (each a) + 1, 2, a));
}
void wrapped<each T>(expand W<each T> v) { printf("%d\n", countof(v)); }

// A pack that turns out to have one element can stand for it.
uint only<each T : IInteger>(expand each T t) { return expand (each t).toUInt(); }
void given<each T : IInteger>(expand each T t) { one(expand (each t).toUInt()); }

// Packs of numbers.
struct Dims<let each D : int>
{
    int product() { int p = 1; expand p *= (int)each D; return p; }
    int count() { return countof(D); }
}
int size<let each D : int>() { Dims<D> d; return d.product() * 10 + d.count(); }

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    inPlaces();
    inOrder(1, 2);
    inOrder();
    together((1, 2), (1.5, 2.5));
    together((1, 2), (1.5, 2.5, 3.5));
    A a = { 1 };
    B b = { 2.0 };
    printf("%d %d\n", sum(a, b), sum(a));
    printf("%d\n", sumOfKnown(a, b));
    kept(1, 2);
    kept();
    W<int> x = { 1 };
    W<float> y = { 2 };
    wrapped(x, y);
    printf("%u\n", only(42));
    given(43);
    printf("%d %d %d\n", size<2, 3, 4>(), size<5>(), size<>());
}
