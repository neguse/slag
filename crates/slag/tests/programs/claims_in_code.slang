// A generic function needs one claim itself and comes to another one through a function that it calls.
// Which of them the program comes to first depends on the types of the functions.
namespace through_functions
{
    interface I0 { int m0(); }
    interface IA { int a(); }
    interface IB { int b(); }
    struct S0 : IA, IB { int v; int a() { return 1; } int b() { return 2; } }
    struct S1 : IA, IB { int v; int a() { return 3; } int b() { return 4; } }
    extension<T : IA> T : I0 { int m0() { return a() * 10 + 1; } }
    extension<T : IB> T : I0 { int m0() { return b() * 10 + 2; } }
    int f0<T : I0>(T t) { return t.m0(); }
    int through<T : IB>(T t) { return f0(t); }
    int of_the_same_type<T : IA & IB>(T t) { return f0(t) * 100 + through(t); }
    int of_another_type<T : IA & IB>(T t, int k) { return f0(t) * 100 + through(t) + k; }
    void run()
    {
        S0 s0 = {};
        S1 s1 = {};
        printf("%d %d\n", of_the_same_type(s0), of_another_type(s1, 10000));
    }
}

// The types of a call are there before the program comes to its arguments. So `through` stands in front of what a call in its arguments needs.
namespace calls_in_arguments
{
    interface I0 { int m0(); }
    interface IA { int a(); }
    interface IB { int b(); }
    struct S0 : IA, IB { int v; int a() { return 1; } int b() { return 2; } }
    struct S1 : IA, IB { int v; int a() { return 1; } int b() { return 2; } }
    struct S2 : IA, IB { int v; int a() { return 1; } int b() { return 2; } }
    struct S3 : IA, IB { int v; int a() { return 1; } int b() { return 2; } }
    extension<T : IA> T : I0 { int m0() { return a() * 10 + 1; } }
    extension<T : IB> T : I0 { int m0() { return b() * 10 + 2; } }
    struct G<T : I0> { T t; int k; T get() { return t; } }
    int f0<T : I0>(T t) { return t.m0(); }
    T same<T : I0>(T t) { return t; }
    G<T> make<T : I0>(T t) { return { t, 3 }; }
    int through<T : IB>(T t) { return f0(t); }
    int in_an_argument<T : IA & IB>(T t, float k) { return through(same(t)); }
    int before_the_call<T : IA & IB>(T t, float k) { T u = same(t); return through(u); }
    int in_a_choice<T : IA & IB>(T t, float k) { return through(k > 1 ? same(t) : t); }
    int in_a_loop<T : IA & IB>(T t, float k)
    {
        int r = 0;
        for (int i = 0; i < 2; i = i + 1)
            r = r * 100 + through(make(t).get());
        return r;
    }
    void run()
    {
        S0 s0 = {};
        S1 s1 = {};
        S2 s2 = {};
        S3 s3 = {};
        printf("%d %d %d %d\n", in_an_argument(s0, 0.5), before_the_call(s1, 0.5), in_a_choice(s2, 0.5), in_a_loop(s3, 0.5));
    }
}

// The fields of `G<T>` do not need the claim. So nobody comes to it for the type, but for functions that get the arguments of the type.
namespace unused_arguments
{
    interface I0 { int m0(); }
    interface IA { int a(); }
    interface IB { int b(); }
    struct S0 : IA, IB { int v; int a() { return 1; } int b() { return 2; } }
    struct S1 : IA, IB { int v; int a() { return 1; } int b() { return 2; } }
    struct S2 : IA, IB { int v; int a() { return 1; } int b() { return 2; } }
    struct S3 : IA, IB { int v; int a() { return 1; } int b() { return 2; } }
    struct S4 : IA, IB { int v; int a() { return 1; } int b() { return 2; } }
    extension<T : IA> T : I0 { int m0() { return a() * 10 + 1; } }
    extension<T : IB> T : I0 { int m0() { return b() * 10 + 2; } }
    struct G<T : I0> { T t; int k; }
    int f0<T : I0>(T t) { return t.m0(); }
    int through<T : IB>(T t) { return f0(t); }
    int field<T : I0>(G<T> g) { return g.k; }
    int only_named() { S0 s = {}; G<S0> g; g.t = s; g.k = 3; return through(g.t) * 10 + g.k; }
    int made() { S1 s = {}; G<S1> g = {}; g.t = s; g.k = 3; return through(g.t) * 10 + g.k; }
    int handed_on() { S2 s = {}; G<S2> g; g.t = s; g.k = 3; return through(g.t) * 10 + field(g); }
    int made_here<T : IA & IB>(T t) { G<T> g = {}; g.t = t; g.k = 3; return through(g.t) * 10 + g.k; }
    int made_with_another_type<T : IA & IB>(T t, int k) { G<T> g = { t, k }; return through(g.t) * 10 + g.k; }
    void run()
    {
        S3 s3 = {};
        S4 s4 = {};
        printf("%d %d %d %d %d\n", only_named(), made(), handed_on(), made_here(s3), made_with_another_type(s4, 3));
    }
}

// The extension looks for `I0` in the claim that it gets. Nobody needs what it finds, but the claim has an answer from then on, and that counts for the other extension.
namespace looked_up_for_nothing
{
    interface I0 { int m0(); }
    interface I1 : I0 { }
    interface I2 : I0 { }
    interface I3 : I2 { }
    struct S0 : I3 { int v; int m0() { return 17; } }
    extension<T : I2> T : I1 { }
    extension<T : I3> T : I0 { int m0() { return 5; } }
    int f<T : I1 & I0>(T t) { return t.m0(); }
    void run() { S0 s = {}; printf("%d\n", f(s)); }
}

void main()
{
    through_functions::run();
    calls_in_arguments::run();
    unused_arguments::run();
    looked_up_for_nothing::run();
}
