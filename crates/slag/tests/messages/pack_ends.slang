#lang 2026

// The ends of a pack, and constraints on its size.

interface IMark {}

void open<each T>(expand each T a) { __first(a); __trimLast(1); }
void filled<each T>(expand each T a) where nonempty(T) { let x = __first(a); }
void sized<let N : int, each T>(expand each T a) where countof(T) == N {}
void pass<each T>(expand each T a) { filled<T>(expand each a); sized<2, T>(expand each a); }

struct Wrong<T, let N : int> where nonempty(T) {}
struct Trimmed<each T> where expand each __trimFirst(T) : IMark {}
struct Fixed<T> where int : IMark {}

struct Shape<let each D : int> {}
void axis(Shape<__shapeReduce((2, 3), 2)> s) {}
void order(Shape<__shapePermute((2, 3), (0, 0))> s) {}
void join(Shape<__shapeConcat((2, 3), (2, 4), 0)> s) {}

void test()
{
    let none = makeTuple();
    __last(none);
    filled();
    filled<>();
    sized<2>(1);
    let t = __packBranch(int, 1, 2);

    // Nothing says what `N` and `T` are. A constraint speaks only of `N`.
    sized(1);
    free();

    countof(1);
    countof(nothing);
}
void free<T>() {}
