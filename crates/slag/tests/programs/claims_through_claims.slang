// An extension can take a part of what it claims from another extension. What code looks up there is the claim of the other one.
void add(inout int r, int k) { r = r * 100 + k; }

namespace parts_of_a_claim
{
    interface I0 { int m0(); }
    interface I1 { int m1(); }
    interface I2 : I1, I0 { int m2(); }
    interface I3 { }
    struct S : I3 { int v; }
    struct G<T : I1> : I3 { T t; }
    extension<T : I3> T : I0, I1 { int m0() { return 6; } int m1() { return 7; } }
    extension<T : I3> T : I1 { int m1() { return 9; } }
    extension<T : I3> T : I2 { int m2() { return 3; } }
    struct U<T : I1> { int get() { return 0; } }
    struct V<T : I0> { int k; }
    int f0<T : I0>(T t) { return t.m0(); }
    int f1<T : I1>(T t) { return t.m1(); }
    int value<T : I0>(V<T> v, T t) { return v.k * 3 + f0(t); }
    int by2<T : I2>(T t) { U<T> u = {}; int r = u.get(); V<T> v = { 8 }; return r + value(v, t); }
    int by3<T : I3>(T t) { return f1(t); }
    int only2<T : I2>(T t) { return 1; }
    int through<T : I3>(T t) { return by2(t); }
    int repeat<each T : I3>(expand each T t) { int r = 0; expand add(r, through(each t)); expand add(r, by3(each t)); return r; }
    void run() { S s = {}; G<S> g = {}; printf("%d %d\n", only2(s), repeat(g, g)); }
}

// So a way that leads through one claim to another one makes no difference to going there directly.
namespace ways_through_a_claim
{
    interface I0 { int m0(); }
    interface I1 { int m1(); }
    interface I2 { }
    interface I3 : I1 { int m3(); }
    interface I4 { }
    struct S : I4 { int v; }
    extension<T : I2> T : I0 { int m0() { return 2; } }
    extension<T : I1> T : I0 { int m0() { return m1() + 1; } }
    extension<T : I4> T : I3, I2 { int m3() { return 6; } }
    extension<T : I4> T : I1 { int m1() { return 4; } }
    struct U<T : I0> { T t; int k; int get() { return k; } }
    struct V<T : I2> { int get() { return 0; } }
    int f0<T : I0>(T t) { return t.m0(); }
    int f1<T : I1>(T t) { return t.m1(); }
    int part<T : I0>(U<T> u) { return u.get(); }
    T same0<T : I0>(T t) { return t; }
    int by0<T : I0>(T t) { U<T> u = { t, 1 }; return part(u); }
    int by1<T : I1>(T t, int k) { return k + f1(t); }
    int by2<T : I2>(T t) { return by0(same0(t)); }
    int by4<T : I4>(T t) { int r = f0(t); add(r, by2(t)); V<T> v = {}; add(r, v.get()); add(r, by1(t, 3)); return r; }
    int repeat<each T : I4>(expand each T t) { int r = 0; expand add(r, by4(each t)); return r; }
    void run() { S s = {}; printf("%d\n", repeat(s, s)); }
}

// Claims can lead to each other in a circle. The one that the program comes to first answers for the type there, too.
namespace ways_in_a_circle
{
    interface I0 { int m0(); }
    interface I1 : I0 { }
    interface I2 : I1 { }
    interface I3 : I0 { }
    interface I4 : I2 { }
    struct S { int v; }
    extension S : I4 { int m0() { return 5; } }
    extension S : I2 { int m0() { return 6; } }
    struct V<T : I1> { T t; int k; }
    extension<T : I1> T : I3 { int m0() { V<T> v = { this, 7 }; return v.k; } }
    int f0<T : I0>(T t) { return t.m0(); }
    T same<T : I1>(T t) { return t; }
    void run() { S s = {}; printf("%d\n", f0(same(s))); }
}

// Of a type that has the interface already, the extension says that it has it.
namespace way_to_itself
{
    interface I0 { int m0(); }
    interface I1 : I0 { }
    interface I2 : I1 { }
    interface I4 : I2 { }
    struct S { int v; }
    extension S : I4 { int m0() { return 5; } }
    extension S : I2 { int m0() { return 6; } }
    struct V<T : I1> { T t; int k; }
    extension<T : I1> T : I1 { int m0() { V<T> v = { this, 7 }; return v.k; } }
    int f0<T : I1>(T t) { return t.m0(); }
    void run() { S s = {}; printf("%d\n", f0(s)); }
}

void main()
{
    parts_of_a_claim::run();
    ways_through_a_claim::run();
    ways_in_a_circle::run();
    way_to_itself::run();
}
