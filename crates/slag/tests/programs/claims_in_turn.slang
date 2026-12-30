// An interface that follows from a claim is answered by the claim that counts for the type.
namespace inherited
{
    interface I0 { int m0(); }
    interface I1 : I0 { int m1(); }
    interface I3 : I1 { int m3(); }
    interface I4 : I3 { int m4(); }
    struct S2 : I4 { int v; int m4() { return 5; } int m3() { return 6; } int m1() { return 7; } int m0() { return 8; } }
    extension S2 : I1 { int m1() { return 10; } int m0() { return 11; } }
    int f0<T : I0>(T t) { return t.m0(); }
    int f1<T : I1>(T t) { return t.m1(); }
    int f3<T : I3>(T t) { return t.m1() * 100 + t.m0(); }
    int f10<T : I1>(T t) { return t.m1() * 100 + t.m0(); }
    void run() { S2 s = {}; printf("%d %d %d %d\n", f0(s), f1(s), f3(s), f10(s)); }
}

// That can be a general extension that asks for the outer interface.
namespace inherited_from_a_general_claim
{
    interface I0 { int m0(); }
    interface I1 : I0 { }
    interface I4 : I1 { }
    struct S0 { int v; }
    extension<T : I4> T : I1 { int m0() { return 5; } }
    extension S0 : I4 { int m0() { return 10; } }
    int f0<T : I0>(T t) { return t.m0(); }
    int g4_0<T : I4>(T t) { return f0(t); }
    void run() { S0 s = {}; printf("%d %d\n", f0(s), g4_0(s)); }
}

// It counts without a call from code that knows the type, too.
namespace inherited_in_generic_code
{
    interface I0 { int m0(); }
    interface I1 : I0 { }
    interface I4 : I1 { }
    struct S0 { int v; }
    extension<T : I4> T : I1 { int m0() { return 5; } }
    extension S0 : I4 { int m0() { return 10; } }
    int f0<T : I0>(T t) { return t.m0(); }
    int g4_0<T : I4>(T t) { return f0(t); }
    void run() { S0 s = {}; printf("%d\n", g4_0(s)); }
}

// Claims that lead to each other stop at the first one that gives the interface.
namespace inherited_deeply
{
    interface I0 { int m0(); }
    interface I1 : I0 { int m1(); }
    interface I3 : I0 { int m3(); }
    interface I4 { int m4(); }
    struct S2 : I4 { int v; int m4() { return 14; } }
    extension<T : I4> T : I3 { int m3() { return 2; } int m0() { return 3; } }
    extension<T> T : I0 where T : I1 where T : I4 { int m0() { return 6; } }
    extension<T : I1 & I3> T : I0 { int m0() { return 1; } }
    extension<T : I4 & I3> T : I1 { int m1() { return 4; } int m0() { return 5; } }
    int f0<T : I0>(T t) { return t.m0(); }
    void run() { S2 s = {}; printf("%d\n", f0(s)); }
}

// In a list of bases the second side of `A & B` stands behind all other bases, and the first claim in this order decides.
namespace sides
{
    interface A { int a(); }
    interface B { int b(); }
    interface C { int c(); }
    interface R { int r(); }
    int f<T : R>(T t) { return t.r(); }
    extension<T : B> T : R { int r() { return 20; } }
    extension<T : C> T : R { int r() { return 30; } }
    struct S : A & B, C { int v; int a() { return 1; } int b() { return 2; } int c() { return 3; } }
    void run() { S s = {}; printf("%d %d\n", f(s), s.r()); }
}

// The same for the bases of an extension.
namespace sides_in_an_extension
{
    interface A { int a(); }
    interface B { int b(); }
    interface C { int c(); }
    interface R { int r(); }
    int f<T : R>(T t) { return t.r(); }
    extension<T : B> T : R { int r() { return 20; } }
    extension<T : C> T : R { int r() { return 30; } }
    struct S { int v; int a() { return 1; } int b() { return 2; } int c() { return 3; } }
    extension S : A & B, C { }
    void run() { S s = {}; printf("%d %d\n", f(s), s.r()); }
}

// Several second sides keep their order.
namespace sides_of_two_bases
{
    interface A { int a(); }
    interface B { int b(); }
    interface C { int c(); }
    interface R { int r(); }
    int f<T : R>(T t) { return t.r(); }
    extension<T : B> T : R { int r() { return 20; } }
    extension<T : C> T : R { int r() { return 30; } }
    interface D { }
    struct S : D & B, A & C { int v; int a() { return 1; } int b() { return 2; } int c() { return 3; } }
    void run() { S s = {}; printf("%d %d\n", f(s), s.r()); }
}

// Among the constraints of a type parameter both sides stay in their place.
namespace sides_of_a_parameter
{
    interface A { int a(); }
    interface B { int b(); }
    interface C { int c(); }
    interface R { int r(); }
    int f<T : R>(T t) { return t.r(); }
    extension<T : B> T : R { int r() { return 20; } }
    extension<T : C> T : R { int r() { return 30; } }
    struct S : A, B, C { int v; int a() { return 1; } int b() { return 2; } int c() { return 3; } }
    int g<T : A & B>(T t) where T : C { return f(t); }
    void run() { S s = {}; printf("%d\n", g(s)); }
}

// So they do among those of an associated type.
namespace sides_of_an_associated_type
{
    interface A { int a(); }
    interface B { int b(); }
    interface C { int c(); }
    interface R { int r(); }
    int f<T : R>(T t) { return t.r(); }
    extension<T : B> T : R { int r() { return 20; } }
    extension<T : C> T : R { int r() { return 30; } }
    struct S : A, C, B { int v; int a() { return 1; } int b() { return 2; } int c() { return 3; } }
    interface H { associatedtype X : A & B, C; X get(); }
    struct K : H { int k; typealias X = S; X get() { S s = {}; return s; } }
    int g<T : H>(T t) { return f(t.get()); }
    void run() { K k = {}; printf("%d\n", g(k)); }
}

// General extensions add interfaces in rounds, and each round goes by the order in which the type got its interfaces.
namespace rounds
{
    interface A { int a(); }
    interface B { int b(); }
    interface E { int e(); }
    interface F { int f(); }
    extension<T : E> T : F { int f() { return 1; } }
    extension<T : B> T : F { int f() { return 2; } }
    extension<T : A> T : B { int b() { return 3; } }
    extension<T : A> T : E { int e() { return 4; } }
    struct S : A { int a() { return 5; } }
    int g<T : F>(T t) { return t.f(); }
    void run() { S s = {}; printf("%d\n", g(s)); }
}

// Calls that turn out to need an implementation that exists are one call from then on, which changes the order of all others.
namespace turn_of_a_known_implementation
{
    interface I0 { int m0(); }
    interface I1 : I0 { int m1(); }
    interface I2 { }
    interface I4 : I1 { }
    interface I5 { int m5(); }
    typealias M0 = I2;
    struct S0 : I4 { int v0; int m1() { return 6; } int m0() { return 7; } }
    struct S1 : M0 { int v1; }
    extension S1 : I1 { int m1() { return 10; } int m0() { return 11; } }
    extension<T : I2> T : I5 { int m5() { return 4; } }
    extension<T : I0> T : I2 { }
    extension<T : I1> T : I5 { int m5() { return 2; } }
    int f0<T : I0>(T t) { return t.m0(); }
    int f1<T : I1>(T t) { return t.m1(); }
    int f5<T : I5>(T t) { return t.m5(); }
    int g0_5<T : I0>(T t) { return f5(t); }
    int g1_5<T : I1>(T t) { return f5(t); }
    void run() { S0 s0 = {}; S1 s1 = {}; printf("%d %d %d %d %d %d %d\n", g0_5(s0), g1_5(s0), f0(s1), f1(s1), f5(s1), g0_5(s1), g1_5(s1)); }
}

// Inherited claims come together with the claim around them.
namespace turn_of_inherited_claims
{
    interface I0 { int m0(); }
    interface I1 { int m1(); }
    interface I2 { int m2(); }
    interface I3 : I1, I2 { }
    typealias M0 = I3;
    struct S0 : I1 { int v0; int m1() { return 6; } }
    struct S2 : I3 { int v2; int m1() { return 9; } }
    struct G<T : I2> : M0 { T t; int m1() { return t.m2() * 1000 + 13; } }
    extension<T : I1> T : I0, I2 { int m0() { return m1() * 1000 + 4; } int m2() { return 5; } }
    extension<T : I2> T : I0 { int m0() { return 2; } }
    int f0<T : I0>(T t) { return t.m0(); }
    int g2_0<T : I2>(T t) { return f0(t); }
    int g3_0<T : I3>(T t) { return f0(t); }
    void run() { S2 s2 = {}; G<S0> g = {}; printf("%d %d %d\n", g3_0(s2), g2_0(g), g3_0(g)); }
}

// The two sides of `A & B` are claims of their own.
namespace turn_of_both_sides
{
    interface I0 { int m0(); }
    interface I1 { int m1(); }
    interface I2 : I1 { int m2(); }
    interface I3 : I2 { }
    interface I4 { int m4(); }
    struct S0 : I3 { int v0; int m2() { return 5; } int m1() { return 6; } }
    struct S1 { int v1;  }
    struct S2 : S1, I4 { int v2; int m4() { return 9; } }
    struct G<T : I4> : I2 { T t; int m2() { return t.m4() * 1000 + 11; } int m1() { return t.m4() * 1000 + 12; } }
    extension<T : I2> T : I4 & I0 { int m4() { return 1; } int m0() { return m2() * 1000 + 2; } }
    extension<T : I0> T : I4 { int m4() { return 3; } }
    int f0<T : I0>(T t) { return t.m0(); }
    int f1<T : I1>(T t) { return t.m1(); }
    int f4<T : I4>(T t) { return t.m4(); }
    int g3_4<T : I3>(T t) { return f4(t); }
    int h0<T : I1 & I0>(T t) { return f4(t); }
    void run() { S0 s0 = {}; G<S2> g = {}; printf("%d %d %d %d %d %d\n", g3_4(s0), h0(s0), f0(g), f1(g), f4(g), h0(g)); }
}

// The same when the bases come from an alias.
namespace turn_through_an_alias
{
    interface I0 { int m0(); }
    interface I1 : I0 { }
    interface I2 { }
    interface I3 { int m3(); }
    interface I4 : I3 { int m4(); }
    interface I5 : I1, I2 { }
    typealias M0 = I3 & I0;
    struct S0 : I2 { int v0; }
    struct S2 : I5, I2 { int v2; }
    extension<T : I0> T : I4 { int m4() { return 8; } int m3() { return 9; } }
    extension<T> T : M0 where T : I2 { int m3() { return 3; } int m0() { return 4; } }
    int f0<T : I0>(T t) { return t.m0(); }
    int f3<T : I3>(T t) { return t.m3(); }
    int f4<T : I4>(T t) { return t.m4(); }
    int g2_4<T : I2>(T t) { return f4(t); }
    int g4_3<T : I4>(T t) { return f3(t); }
    void run() { S0 s0 = {}; S2 s2 = {}; printf("%d %d %d %d\n", g2_4(s0), f0(s2), f3(s2), g4_3(s2)); }
}

// What a type gets twice counts at its first place.
namespace turn_through_a_base
{
    interface I0 { }
    interface I1 { int m1(); }
    interface I2 : I0, I1 { }
    interface I3 { int m3(); }
    typealias M0 = I3;
    struct S0 { int v0;  }
    struct S1 : I1 { int v1; int m1() { return 4; } }
    struct S2 : S0, I2 { int v2; int m1() { return 8; } }
    struct G<T : I3> : I2, I1 { T t; int m1() { return t.m3() * 1000 + 13; } }
    extension<T : I0> T : I3 { int m3() { return 1; } }
    extension<T : I1> T : M0 { int m3() { return m1() * 1000 + 2; } }
    int f3<T : I3>(T t) { return t.m3(); }
    int g1_3<T : I1>(T t) { return f3(t); }
    void run() { S2 s2 = {}; G<S1> g = {}; printf("%d %d %d\n", g1_3(s2), f3(g), g1_3(g)); }
}

// A claim can have two ways to an interface. The second one is looked up in the claim itself, and what waits for it gets its turn again.
namespace turn_of_a_second_way
{
    interface I0 { int m0(); }
    interface I1 : I0 { int m1(); }
    interface I2 : I1 { }
    interface I3 : I2, I1 { }
    interface I4 { int m4(); }
    struct S2 : I1 { int v; int m1() { return 14; } int m0() { return 15; } }
    struct G<T : I0> : I3 { T t; int m1() { return t.m0() * 1000 + 24; } int m0() { return t.m0() * 1000 + 25; } }
    extension<T> T : I4 where T : I0 where T : I3 { int m4() { return m0() * 1000 + 1; } }
    extension<T> T : I4 where T : I0 { int m4() { return 3; } }
    int f1<T : I1>(T t) { return t.m1(); }
    int f4<T : I4>(T t) { return t.m4(); }
    int g1_4<T : I1>(T t) { return f4(t); }
    int g2_1<T : I2>(T t) { return f1(t); }
    void run() { S2 s = {}; G<S2> g = {}; printf("%d %d %d %d\n", g1_4(s), f4(g), g1_4(g), g2_1(g)); }
}

void main()
{
    inherited::run();
    inherited_from_a_general_claim::run();
    inherited_in_generic_code::run();
    inherited_deeply::run();
    sides::run();
    sides_in_an_extension::run();
    sides_of_two_bases::run();
    sides_of_a_parameter::run();
    sides_of_an_associated_type::run();
    rounds::run();
    turn_of_a_known_implementation::run();
    turn_of_inherited_claims::run();
    turn_of_both_sides::run();
    turn_through_an_alias::run();
    turn_through_a_base::run();
    turn_of_a_second_way::run();
}
