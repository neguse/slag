// Two extensions give each of these types `I2`. The one that the program comes to first counts for the type everywhere, and the program can come to it through a value.
interface I0 { int m0(); }
interface I1 { int m1(); }
interface I2 { int m2(); }
extension<T : I0> T : I2 { int m2() { return 3; } }
extension<T : I1> T : I2 { int m2() { return 4; } }
int f2<T : I2>(T t) { return t.m2(); }
struct Empty<T : I2> { }
struct Of<T : I2> { int k; }
struct Pair<A, B> { A a; B b; int k; }

// A struct uses the types of its fields, so what it needs for them comes with it.
namespace fields
{
    struct S : I0, I1 { int m0() { return 1; } int m1() { return 2; } }
    struct With<T : I0> { Of<T> of; int k; }
    int take<T : I0>(With<T> a) { return a.k + 1; }
    int by0<T : I0>(T t) { return f2(t); }
    int by1<T : I1>(T t) { return f2(t); }
    void run() { S s = {}; With<S> a = {}; printf("%d\n", take(a) * 100 + by1(s) * 10 + by0(s)); }
}

// A list can leave out a field that has the type of a parameter. Nothing but the type is used for its value then.
namespace left_out
{
    struct S : I0, I1 { int m0() { return 1; } int m1() { return 2; } }
    int make<T : I0>(T t) { Pair<T, Of<T>> a = { t }; return a.k + 1; }
    int by0<T : I0>(T t) { return f2(t); }
    int by1<T : I1>(T t) { return f2(t); }
    void run() { S s = {}; printf("%d\n", make(s) * 100 + by1(s) * 10 + by0(s)); }
}

// If the list has something for the field, that is made with all arguments of its type.
namespace not_left_out
{
    struct S : I0, I1 { int m0() { return 1; } int m1() { return 2; } }
    int make<T : I0>(T t) { Pair<T, Of<T>> a = { t, { 1 } }; return a.k + 1; }
    int by0<T : I0>(T t) { return f2(t); }
    int by1<T : I1>(T t) { return f2(t); }
    void run() { S s = {}; printf("%d\n", make(s) * 100 + by1(s) * 10 + by0(s)); }
}

// The same holds for the elements of an array.
namespace left_out_of_elements
{
    struct S : I0, I1 { int m0() { return 1; } int m1() { return 2; } }
    int make<T : I0>(T t) { Pair<int, Of<T>> a[2] = { { 1 }, {} }; return a[1].k + 1; }
    int by0<T : I0>(T t) { return f2(t); }
    int by1<T : I1>(T t) { return f2(t); }
    void run() { S s = {}; printf("%d\n", make(s) * 100 + by1(s) * 10 + by0(s)); }
}

// A struct without fields needs nothing but its type, either.
namespace without_fields
{
    struct S : I0, I1 { int m0() { return 1; } int m1() { return 2; } }
    int take<T : I0>(Empty<T> a) { return 1; }
    int make<T : I0>(T t) { return take<T>({}); }
    int by0<T : I0>(T t) { return f2(t); }
    int by1<T : I1>(T t) { return f2(t); }
    void run() { S s = {}; printf("%d\n", make(s) * 100 + by1(s) * 10 + by0(s)); }
}

void main()
{
    fields::run();
    left_out::run();
    not_left_out::run();
    left_out_of_elements::run();
    without_fields::run();
}
