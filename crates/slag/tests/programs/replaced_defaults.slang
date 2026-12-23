// A method that a call for the requirement fits takes the place of the default, also when its signature is another one.
interface IFoo
{
    static int plain(This value);
    static int of(This value, int k) { return -k; }
}
interface IBar
{
    int wide(int x) { return -x; }
    static int narrow(int x) { return -x; }
    int other(int x) { return -x; }
}

struct S : IFoo
{
    int x;
    int plain() { return x; }
    override int of(int k) { return x * k; }
}
struct U : IFoo
{
    int x;
    static int plain(This v) { return v.x + 1; }
    int plain() { return 0; }
    override static int of(This v, int k) { return v.x + k; }
}
struct V : IFoo
{
    static int plain(This v) { return 3; }
}

struct T : IBar
{
    override int wide(float x) { return int(x * 2.5); }
    override static int narrow(int64_t x) { return int(x) * 3; }
    // No call for the requirement fits this one, so the default stays.
    int other(int x, int y) { return x * y; }
}
struct W : IBar {}

int foo<X : IFoo>(X v) { return X.plain(v) * 1000 + X.of(v, 7); }
void bar(IBar v) { printf("%d %d %d\n", v.wide(3), bar_narrow(v), v.other(3)); }
int bar_narrow<X : IBar>(X v) { return X.narrow(3); }

void main()
{
    S s = { 5 };
    U u = { 6 };
    printf("%d %d %d\n", foo(s), foo(u), foo(V()));
    IBar[2] all = { T(), W() };
    for (int i = 0; i < 2; i++) bar(all[i]);
}
