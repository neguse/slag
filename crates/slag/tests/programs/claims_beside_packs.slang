// Two extensions give each of these types `I3`. The one that the program comes to first counts for the type everywhere.
interface I0 { int m0(); }
interface I1 : I0 { }
interface I2 : I0 { }
interface I3 { int m3(); }
extension<T : I0> T : I3 { int m3() { return m0() * 10 + 1; } }
extension<T : I2> T : I3 { int m3() { return m0() * 10 + 2; } }
int f3<T : I3>(T t) { return t.m3(); }
int by1<T : I1>(T t) { return f3(t); }
int by2<T : I2>(T t) { return f3(t); }
void add(inout int r, int k) { r = r * 1000 + k; }

// What an `expand` repeats comes before what stands behind it, and the last element comes first.
namespace elements
{
    struct A : I1, I2 { int v; int m0() { return 5; } }
    struct B : I1, I2 { int v; int m0() { return 6; } }
    int repeat<each T : I2>(expand each T t) { int r = 0; expand add(r, by2(each t)); return r; }
    int inside<T : I1 & I2, U : I1 & I2>(T t, U u) { return repeat(t, u); }
    int other<T : I1 & I2, U : I1 & I2>(T t, U u) { return by1(t) * 1000 + by1(u); }
    void run() { A a = {}; B b = {}; printf("%d %d\n", inside(a, b), other(b, a)); }
}

// The same type can stand in a pack more than once.
namespace elements_of_one_type
{
    struct A : I1, I2 { int v; int m0() { return 5; } }
    struct B : I1, I2 { int v; int m0() { return 6; } }
    int repeat<each T : I2>(expand each T t) { int r = 0; expand add(r, by2(each t)); return r; }
    int inside<T : I1 & I2, U : I1 & I2>(T t, U u) { return repeat(t, u, t); }
    int other<T : I1 & I2, U : I1 & I2>(T t, U u) { return by1(t) * 1000 + by1(u); }
    void run() { A a = {}; B b = {}; printf("%d %d\n", inside(a, b), other(b, a)); }
}

// What a function needs without the elements has its place among what the `expand` needs.
namespace beside_the_elements
{
    struct A : I1, I2 { int v; int m0() { return 5; } }
    struct B : I1, I2 { int v; int m0() { return 6; } }
    struct C : I1, I2 { int v; int m0() { return 7; } }
    struct D : I1, I2 { int v; int m0() { return 8; } }
    int before<U : I1, each T : I2>(U u, expand each T t) { int r = by1(u); expand add(r, by2(each t)); return r; }
    int behind<U : I1, each T : I2>(U u, expand each T t) { int r = 0; expand add(r, by2(each t)); return r * 1000 + by1(u); }
    int inside<T : I1 & I2, U : I1 & I2>(T t, U u) { return before(t, t, u); }
    int inside_too<T : I1 & I2, U : I1 & I2>(T t, U u) { return behind(t, t, u); }
    int other<T : I1 & I2, U : I1 & I2>(T t, U u) { return f3(t) * 1000 + f3(u); }
    void run() { A a = {}; B b = {}; C c = {}; D d = {}; printf("%d %d %d %d\n", inside(a, b), other(b, a), inside_too(c, d), other(d, c)); }
}

// A tuple of known types is repeated for each of them, too, also in code that has no parameters.
namespace tuples
{
    struct A : I1, I2 { int v; int m0() { return 5; } }
    struct B : I1, I2 { int v; int m0() { return 6; } }
    struct C : I1, I2 { int v; int m0() { return 7; } }
    struct D : I1, I2 { int v; int m0() { return 8; } }
    int before(A a, B b) { let p = makeTuple(a, b); int r = 0; expand add(r, by2(each p)); return r * 1000 + by1(a) + by1(b); }
    int in_generic_code<T : I1, U : I1>(T t, U u)
    {
        let p = makeTuple(C(), D());
        int of_parameters = by1(t) % 10 * 10 + by1(u) % 10;
        int r = 0;
        expand add(r, by2(each p));
        return r * 100 + of_parameters;
    }
    void run() { A a = {}; B b = {}; C c = {}; D d = {}; printf("%d %d %d\n", before(a, b), f3(b), in_generic_code(c, d)); }
}

// Methods of the elements of such a tuple are those of an interface that all of them have.
namespace methods_of_elements
{
    struct A : I0 { int v; int m0() { return v; } }
    struct B : I0 { int v; int m0() { return v + 1; } }
    int repeat(A a, B b) { let p = makeTuple(a, b); int r = 0; expand add(r, (each p).m0()); return r; }
    void run() { A a = { 5 }; B b = { 6 }; printf("%d\n", repeat(a, b)); }
}

// The arguments of a struct can belong to a pack.
namespace structs
{
    struct A : I1, I2 { int v; int m0() { return 5; } }
    struct B : I1, I2 { int v; int m0() { return 6; } }
    struct Of<T : I2> { T t; int get() { return by2(t); } }
    int repeat<each T : I2>(expand Of<each T> t) { int r = 0; expand add(r, (each t).get()); return r; }
    int inside<T : I2, U : I2>(T t, U u) { Of<T> a = { t }; Of<U> b = { u }; return repeat<T, U>(a, b); }
    int other<T : I1, U : I1>(T t, U u) { return by1(t) * 1000 + by1(u); }
    void run() { A a = {}; B b = {}; printf("%d %d\n", inside(a, b), other(b, a)); }
}

// Two parameters can get the same type, and then what depends on them is one thing.
namespace parameters_of_one_type
{
    interface J0 { }
    interface J1 { int m1(); }
    interface J2 { }
    struct S : J0 { int v; }
    extension<T : J0> T : J1, J2 { int m1() { return 1; } }
    extension<T : J2> T : J1 { int m1() { return 2; } }
    int f1<T : J1>(T t) { return t.m1(); }
    int through<T : J1>(T t) { return f1(t); }
    int repeat<U : J2, each T : J1>(U u, expand each T t) { return through(u); }
    void run() { S s = {}; printf("%d\n", repeat(s, s, s, s)); }
}

void main()
{
    elements::run();
    elements_of_one_type::run();
    beside_the_elements::run();
    tuples::run();
    methods_of_elements::run();
    structs::run();
    parameters_of_one_type::run();
}
