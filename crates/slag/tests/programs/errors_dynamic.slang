// Errors whose type is an interface, and errors of methods that are chosen while the program runs.
interface IError { int code(); }
interface IThing { int get(); [mutating] void add(int x) throws IError; }
struct A : IError { int v; int code() { return v; } }
struct B : IError { float v; int code() { return -int(v); } }
struct P : IThing { int v; int get() { return v; } [mutating] void add(int x) throws IError { if (x > 2) { A a = { x }; IError e = a; throw e; } v += x; } }
struct Q : IThing { float v; int get() { return int(v * 2); } [mutating] void add(int x) throws IError { v += x; if (x > 1) { B b = { v }; IError e = b; throw e; } } }
IThing make(int k) throws IError
{
    if (k == 0) { P p = { 10 }; return p; }
    if (k == 1) { Q q = { 1.5 }; return q; }
    A a = { 99 };
    IError e = a;
    throw e;
}
int run(int k, int x) throws IError
{
    IThing t = try make(k);
    do { try t.add(x); }
    catch (e : IError) { if (e.code() == 3) throw e; return e.code() * 1000 + t.get(); }
    return t.get();
}
int all(int k, int x) { do { return try run(k, x); } catch (e : IError) { return -e.code(); } }

enum E { Bad = 3 }
interface IMaker { static int make(int x) throws E; }
struct One : IMaker { static int make(int x) throws E { if (x > 1) throw E.Bad; return x; } }
struct Two : IMaker { static int make(int x) throws E { throw E.Bad; } }
int made(IMaker m, int x) { do { return try m.make(x); } catch (e : E) { return -int(e); } }

void main()
{
    // Changes that a method made before it threw are lost, because they were made to a copy of the value inside.
    for (int i = 0; i < 12; i++)
        printf("%d\n", all(i / 4, i % 4));
    One one;
    Two two;
    IMaker a = one, b = two;
    printf("%d %d %d\n", made(a, 1), made(a, 2), made(b, 1));
}
