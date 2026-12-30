// A type has one implementation of an interface in the whole program.
// Its own claim counts as soon as code without type parameters needs it, here in a function that `main` calls through another one.
namespace used_directly
{
    interface IFoo { int foo(); }
    interface IBar { int bar(); }
    extension<T : IFoo> T : IBar { int bar() { return 1; } }
    struct S : IFoo, IBar { int v; int foo() { return 7; } int bar() { return 2; } }
    int b<T : IBar>(T t) { return t.bar(); }
    int g<T : IFoo>(T t) { return b(t); }
    int direct(S s) { return b(s); }
    int deep(S s) { return direct(s); }
    void run() { S s = {}; printf("%d %d\n", g(s), deep(s)); }
}

// The calls that come before that code get the same implementation.
namespace used_directly_later
{
    interface IFoo { int foo(); }
    interface IBar { int bar(); }
    extension<T : IFoo> T : IBar { int bar() { return 1; } }
    struct S : IFoo, IBar { int v; int foo() { return 7; } int bar() { return 2; } }
    int b<T : IBar>(T t) { return t.bar(); }
    int g<T : IFoo>(T t) { return b(t); }
    int direct(S s) { return b(s); }
    void run() { S s = {}; printf("%d %d\n", g(s), direct(s)); }
}

// So does a function that only needs it beside a type parameter.
namespace used_beside_a_parameter
{
    interface IFoo { int foo(); }
    interface IBar { int bar(); }
    extension<T : IFoo> T : IBar { int bar() { return 1; } }
    struct S : IFoo, IBar { int v; int foo() { return 7; } int bar() { return 2; } }
    int b<T : IBar>(T t) { return t.bar(); }
    int g<T : IFoo>(T t) { return b(t); }
    int gd<T : IFoo>(T t, S s) { return g(t) * 16 + b(s); }
    void run() { S s = {}; printf("%d %d\n", g(s), gd(s, s)); }
}

// Associated types come from the implementation that counts.
namespace types_inside
{
    interface IFoo { int foo(); }
    interface IBar { associatedtype A : IGet; static const int N; A bar(); }
    interface IGet { int get(); __init(int x); }
    struct One : IGet { int x; __init(int y) { x = y; } int get() { return x; } }
    struct Two : IGet { int x; int z; __init(int y) { x = y; z = 100; } int get() { return x + z; } }
    extension<T : IFoo> T : IBar { typealias A = One; static const int N = 3; One bar() { return One(1); } }
    struct S : IFoo, IBar { int v; int foo() { return 7; } typealias A = Two; static const int N = 5; Two bar() { return Two(2); } }
    int b<T : IBar>(T t) { return t.bar().get(); }
    int g<T : IFoo>(T t) { return b(t); }
    int direct(S s) { return b(s); }
    void run() { S s = {}; printf("%d %d\n", g(s), direct(s)); }
}

// Of two general extensions the one counts that a call needs first, also for the calls that only know the other one.
namespace two_general_claims
{
    interface IFoo { int foo(); }
    interface IBar { int bar(); }
    interface IBaz { int baz(); }
    extension<T : IFoo> T : IBar { int bar() { return 1; } }
    extension<T : IBaz> T : IBar { int bar() { return 5; } }
    struct S : IFoo, IBaz { int v; int foo() { return 7; } int baz() { return 8; } }
    int b1<T : IBar>(T t) { return t.bar(); }
    int b2<T : IBar>(T t) { return t.bar() * 3; }
    int g<T : IFoo>(T t) { return b2(t); }
    int g1<T : IFoo>(T t) { return b1(t); }
    int gz<T : IBaz>(T t) { return b2(t); }
    int gz1<T : IBaz>(T t) { return b1(t); }
    void run() { S s = {}; printf("%d %d %d %d\n", g(s), gz1(s), gz(s), g1(s)); }
}

// The same with the calls in another order.
namespace two_general_claims_turned
{
    interface IFoo { int foo(); }
    interface IBar { int bar(); }
    interface IBaz { int baz(); }
    extension<T : IFoo> T : IBar { int bar() { return 1; } }
    extension<T : IBaz> T : IBar { int bar() { return 5; } }
    struct S : IFoo, IBaz { int v; int foo() { return 7; } int baz() { return 8; } }
    int b1<T : IBar>(T t) { return t.bar(); }
    int b2<T : IBar>(T t) { return t.bar() * 3; }
    int g1<T : IFoo>(T t) { return b1(t); }
    int gz<T : IBaz>(T t) { return b2(t); }
    void run() { S s = {}; printf("%d %d\n", gz(s), g1(s)); }
}

// A generic struct keeps its own claim beside the general one, so both are in use.
namespace generic_struct
{
    interface I0 { int m0(); }
    interface I1 : I0 { }
    interface I3 { }
    struct S0 : I3 { int v0; }
    struct G<T : I0> : I1, I3 { T t; int m0() { return t.m0() * 256 + 15; } }
    extension<T> T : I0 where T : I3 { int m0() { return 1; } }
    int f0<T : I0>(T t) { return t.m0(); }
    int g1_0<T : I1>(T t) { return f0(t); }
    int g3_0<T : I3>(T t) { return f0(t); }
    void run() { G<S0> g = {}; printf("%d %d\n", g1_0(g), g3_0(g)); }
}

// The order of the calls does not change that.
namespace generic_struct_turned
{
    interface I0 { int m0(); }
    interface I3 { }
    struct S0 : I3 { int v0; }
    struct G<T : I0> : I0, I3 { T t; int m0() { return t.m0() * 256 + 15; } }
    extension<T> T : I0 where T : I3 { int m0() { return 1; } }
    int f0<T : I0>(T t) { return t.m0(); }
    int g3_0<T : I3>(T t) { return f0(t); }
    void run() { G<S0> g = {}; printf("%d %d\n", g3_0(g), f0(g)); }
}

// The general claims of such a struct are one implementation again.
namespace generic_struct_with_two_general_claims
{
    interface I0 { int m0(); }
    interface I3 { }
    interface I4 { }
    struct S0 : I3 { int v0; }
    struct G<T : I3> : I3, I4 { T t; }
    extension<T> T : I0 where T : I3 { int m0() { return 1; } }
    extension<T> T : I0 where T : I4 { int m0() { return 5; } }
    int f0<T : I0>(T t) { return t.m0(); }
    int h0<T : I0>(T t) { return t.m0() * 2; }
    int g3_0<T : I3>(T t) { return f0(t); }
    int g3_h<T : I3>(T t) { return h0(t); }
    int g4_h<T : I4>(T t) { return h0(t); }
    void run() { G<S0> g = {}; printf("%d %d %d\n", g4_h(g), g3_0(g), g3_h(g)); }
}

// An extension for one of its instances is a claim of its own, too.
namespace extension_for_one_argument
{
    interface I0 { int m0(); }
    interface I3 { }
    interface I4 { }
    struct S0 : I3 { int v0; }
    struct G<T : I3> : I3, I4 { T t; }
    extension<T> T : I0 where T : I3 { int m0() { return 1; } }
    extension G<S0> : I0 { int m0() { return 6; } }
    int f0<T : I0>(T t) { return t.m0(); }
    int h0<T : I0>(T t) { return t.m0() * 2; }
    int g3_0<T : I3>(T t) { return f0(t); }
    int g3_h<T : I3>(T t) { return h0(t); }
    void run() { G<S0> g = {}; printf("%d %d %d\n", f0(g), g3_0(g), g3_h(g)); }
}

// Types of the library behave like structs without parameters.
namespace vector_of_one_length
{
    interface I0 { int m0(); }
    interface I3 { }
    extension<T> T : I0 where T : I3 { int m0() { return 1; } }
    extension float3 : I3 { }
    extension float3 : I0 { int m0() { return 7; } }
    int f0<T : I0>(T t) { return t.m0(); }
    int h0<T : I0>(T t) { return t.m0() * 2; }
    int g3_0<T : I3>(T t) { return f0(t); }
    void run() { float3 g = {}; printf("%d %d\n", g3_0(g), h0(g)); }
}

// An extension with a length as its parameter is no better than a general one, so the first call decides.
namespace vector_of_any_length
{
    interface I0 { int m0(); }
    interface I3 { }
    extension<T> T : I0 where T : I3 { int m0() { return 1; } }
    extension<let N : int> vector<float, N> : I3 { }
    extension<let N : int> vector<float, N> : I0 { int m0() { return 9; } }
    int f0<T : I0>(T t) { return t.m0(); }
    int h0<T : I0>(T t) { return t.m0() * 2; }
    int g3_0<T : I3>(T t) { return f0(t); }
    void run() { float3 g = {}; printf("%d %d\n", h0(g), g3_0(g)); }
}

// The same for a generic type of the library.
namespace optional
{
    interface I0 { int m0(); }
    interface I3 { }
    extension<T> T : I0 where T : I3 { int m0() { return 1; } }
    extension Optional<int> : I3 { }
    extension Optional<int> : I0 { int m0() { return 7; } }
    int f0<T : I0>(T t) { return t.m0(); }
    int h0<T : I0>(T t) { return t.m0() * 2; }
    int g3_0<T : I3>(T t) { return f0(t); }
    void run() { Optional<int> g = {}; printf("%d %d\n", g3_0(g), h0(g)); }
}

// A tuple is no exception.
namespace tuple
{
    interface I0 { int m0(); }
    interface I3 { }
    extension<T> T : I0 where T : I3 { int m0() { return 1; } }
    extension Tuple<int, int> : I3 { }
    extension Tuple<int, int> : I0 { int m0() { return 7; } }
    int f0<T : I0>(T t) { return t.m0(); }
    int h0<T : I0>(T t) { return t.m0() * 2; }
    int g3_0<T : I3>(T t) { return f0(t); }
    void run() { Tuple<int, int> g = {}; printf("%d %d\n", g3_0(g), h0(g)); }
}

// A struct whose fields depend on the claim is another struct for each of them. Enumerations keep both claims.
namespace fields
{
    interface IA { int a(); }
    interface IBar { associatedtype A : IA; A make(int x); }
    struct One : IA { int p; int a() { return p; } }
    struct Two : IA { int p; int q; int a() { return p * 100 + q; } }
    interface IFoo { }
    enum S : int { P, Q }
    extension S : IFoo { }
    extension S : IBar { typealias A = One; A make(int x) { A r; r.p = x; return r; } }
    extension<T : IFoo> T : IBar { typealias A = Two; A make(int x) { A r; r.p = x; r.q = x + 1; return r; } }
    struct Foo<T : IBar> { T.A a; int b; int sum() { return a.a() + b; } }
    int f0<T : IBar>(T t) { Foo<T> f; f.a = t.make(3); f.b = 1000; return f.sum(); }
    int f1<T : IFoo>(T t) { return f0(t); }
    void run() { S s = S.P; printf("%d %d\n", f0(s), f1(s)); }
}

// The same for a generic struct, whose value also leaves the functions.
namespace fields_of_generic_structs
{
    interface IA { int a(); }
    interface IBar { associatedtype A : IA; A make(int x); }
    struct One : IA { int p; int a() { return p; } }
    struct Two : IA { int p; int q; int a() { return p * 100 + q; } }
    interface IFoo { }
    struct S<U> : IFoo, IBar { U v; typealias A = One; A make(int x) { A r; r.p = x; return r; } }
    extension<T : IFoo> T : IBar { typealias A = Two; A make(int x) { A r; r.p = x; r.q = x + 1; return r; } }
    struct Foo<T : IBar> { T.A a; int b; int sum() { return a.a() + b; } }
    Foo<T> mk<T : IBar>(T t) { Foo<T> f; f.a = t.make(3); f.b = 1000; return f; }
    int f0<T : IBar>(T t) { return mk(t).sum(); }
    int f1<T : IFoo>(T t) { return f0(t); }
    void run() { S<int> s = {1}; Foo<S<int> > z = mk(s); printf("%d %d %d\n", f0(s), f1(s), z.a.a()); }
}

// A static variable of a generic function belongs to one claim.
namespace static_variables
{
    interface IA { int a(); }
    interface IBar { associatedtype A : IA; A make(int x); }
    struct One : IA { int p; int a() { return p; } }
    struct Two : IA { int p; int q; int a() { return p * 100 + q; } }
    interface IFoo { }
    enum S : int { P, Q }
    extension S : IFoo { }
    extension S : IBar { typealias A = One; A make(int x) { A r; r.p = x; return r; } }
    extension<T : IFoo> T : IBar { typealias A = Two; A make(int x) { A r; r.p = x; r.q = x + 1; return r; } }
    int cnt<T : IBar>(T t) { static int n = 10; n += t.make(1).a(); return n; }
    int f0<T : IBar>(T t) { return cnt(t); }
    int f1<T : IFoo>(T t) { return cnt(t); }
    void run() { S s = S.P; printf("%d %d %d %d\n", f0(s), f1(s), f0(s), f1(s)); }
}

// A struct may claim again what its base has claimed.
namespace base_with_the_same_claim
{
    interface I0 { int m0(); }
    struct A : I0 { int v; int m0() { return 1; } }
    struct S : A, I0 { int w; int m0() { return 2; } }
    int g<T : I0>(T t) { return t.m0(); }
    void run() { S s = {}; A a = {}; printf("%d %d\n", g(a), g(s)); }
}

// It may also get the interface through another one.
namespace base_with_a_claim_inside
{
    interface I0 { int m0(); }
    interface I2 { int m2(); }
    interface I1 : I2, I0 { int x(); }
    struct A : I0 { int v; int m0() { return 1; } }
    struct S : A, I1, I0 { int w; int m0() { return 2; } int x() { return 3; } int m2() { return 4; } }
    int g<T : I0>(T t) { return t.m0(); }
    int h<T : I2>(T t) { return t.m2(); }
    void run() { S s = {}; A a = {}; printf("%d %d %d\n", g(a), g(s), h(s)); }
}

// Which of two members with equal parameters answers an interface. Their marks for derivatives do not matter where both fit.
namespace members_from_two_extensions
{
    interface IA { static int pick(int x); }
    interface IB : IA { [Differentiable] float grow(float x); }
    interface IC : IB { int more(); }
    struct S { int v; }
    extension S : IA { static int pick(int x) { return 1; } [Differentiable] float grow(float x) { return x * 3; } }
    extension S : IC { static int pick(int x) { return 2; } [Differentiable] float grow(float x) { return x * 5; } int more() { return 9; } }
    int fb<T : IB>(T t) { return int(t.grow(1.0)); }
    int fc<T : IC>(T t) { return T.pick(0) * 16 + int(t.grow(1.0)); }
    void run() { S s = {}; printf("%d %d\n", fb(s), fc(s)); }
}

// Where only one of them has the derivative that the interface asks for, it is that one.
namespace members_with_and_without_derivatives
{
    interface IA { static int pick(int x); }
    interface IB : IA { [Differentiable] float grow(float x); }
    interface IC : IB { int more(); }
    struct S { int v; }
    extension S : IA { static int pick(int x) { return 1; } float grow(float x) { return x * 3; } }
    extension S : IC { static int pick(int x) { return 2; } [Differentiable] float grow(float x) { return x * 5; } int more() { return 9; } }
    int fb<T : IB>(T t) { return int(t.grow(1.0)); }
    int fc<T : IC>(T t) { return T.pick(0) * 16 + int(t.grow(1.0)); }
    void run() { S s = {}; printf("%d %d\n", fb(s), fc(s)); }
}

// The member of the struct itself goes before the one of the extension that claims the interface around.
namespace members_of_the_struct_first
{
    interface IB { int grow(int x); }
    interface IC : IB { int more(); }
    struct S { int v; int grow(int x) { return x * 3; } }
    extension S : IC { int grow(int x) { return x * 5; } int more() { return 9; } }
    int fb<T : IB>(T t) { return t.grow(1); }
    void run() { S s = {}; printf("%d\n", fb(s)); }
}

// It does so with a derivative that the other one does not have.
namespace members_of_the_struct_with_derivatives
{
    interface IB { [Differentiable] int grow(int x); }
    interface IC : IB { int more(); }
    struct S { int v; [Differentiable] int grow(int x) { return x * 3; } }
    extension S : IC { int grow(int x) { return x * 5; } int more() { return 9; } }
    int fb<T : IB>(T t) { return t.grow(1); }
    void run() { S s = {}; printf("%d\n", fb(s)); }
}

// A claim without members of its own finds the member with the derivative behind the one without it.
namespace members_behind_others
{
    interface IB { [Differentiable] int grow(int x); }
    struct S { int v; }
    extension S { int grow(int x) { return x * 3; } }
    extension S { [Differentiable] int grow(int x) { return x * 5; } }
    extension S : IB { }
    int fb<T : IB>(T t) { return t.grow(1); }
    void run() { S s = {}; printf("%d\n", fb(s)); }
}

void main()
{
    used_directly::run();
    used_directly_later::run();
    used_beside_a_parameter::run();
    types_inside::run();
    two_general_claims::run();
    two_general_claims_turned::run();
    generic_struct::run();
    generic_struct_turned::run();
    generic_struct_with_two_general_claims::run();
    extension_for_one_argument::run();
    vector_of_one_length::run();
    vector_of_any_length::run();
    optional::run();
    tuple::run();
    fields::run();
    fields_of_generic_structs::run();
    static_variables::run();
    base_with_the_same_claim::run();
    base_with_a_claim_inside::run();
    members_from_two_extensions::run();
    members_with_and_without_derivatives::run();
    members_of_the_struct_first::run();
    members_of_the_struct_with_derivatives::run();
    members_behind_others::run();
}
