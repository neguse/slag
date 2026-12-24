// Interfaces as the types of parameters, and finding out what is inside of a value.

interface IBase { int base(); }
interface IThing : IBase { int get(); }

struct One : IThing
{
    int v;
    int get() { return v; }
    int base() { return 100 + v; }
}

struct Two : IThing
{
    int v;
    int get() { return v * 2; }
    int base() { return 200 + v; }
}

int base(IBase a) { return a.base(); }

// A generic function is better than one that takes the interface.
int any(IThing a) { return 1; }
int any<T>(T a) { return 2; }
int thing(IThing a) { return 1; }
int thing<T : IThing>(T a) { return 2; }
int derived(IBase a) { return 1; }
int derived<T : IThing>(T a) { return 2; }

int both(IThing a, IThing b) { return a.get() * 10 + b.get(); }
int first_two(IThing a[2]) { return a[0].get() * 10 + a[1].get(); }

int change(inout IThing a)
{
    Two two;
    two.v = a.get() + 1;
    a = two;
    int r = a.get();
    return r;
}

int make(out IThing a)
{
    Two two = { 40 };
    a = two;
    int r = a.get();
    return r;
}

int which(IThing a) { return (a is One) ? 1 : (a is Two) ? 2 : 3; }

int inside(IThing a)
{
    if (let one = a as One)
        return one.v;
    if (let two = a as Two)
        return -two.v;
    return 0;
}

int is_one<T : IThing>(T a) { return (a is One) ? 1 : 0; }
int as_one<T : IThing>(T a) { return (a as One).hasValue ? 1 : 0; }

// A function that fulfils a requirement can take more, as long as it says what to use then.
interface ILast { int last(const __ref int a[3]); }
struct Scaled : ILast
{
    int last(const __ref int a[3], int scale = 2) { return a[2] * scale; }
}
int last<T : ILast>(T of, __ref int a[3]) { return of.last(a); }

void test(One one, IThing i)
{
    printf("%d %d\n", base(one), base(i));
    printf("%d %d\n", any(one), any(Two(1)));
    printf("%d %d\n", thing(one), thing(i));
    printf("%d %d\n", derived(one), derived(i));
    printf("%d\n", both(one, i));
    IThing a[2] = { one, i };
    printf("%d\n", first_two(a));
    IThing c = one;
    printf("%d\n", change(c));
    printf("%d\n", c.get());
    printf("%d\n", make(c));
    printf("%d\n", c.get());
    printf("%d %d\n", which(one), which(i));
    printf("%d %d\n", inside(one), inside(i));
    printf("%d %d %d %d\n", is_one(one), is_one(i), as_one(one), as_one(i));
    printf("%d\n", int(i is IThing));
    IBase b = i;
    printf("%d %d\n", b.base(), (b is One) ? 1 : 0);
}

void main()
{
    One one = { 3 };
    Two two = { 4 };
    test(one, two);
    test(one, one);
    int a[3] = { 1, 2, 3 };
    printf("%d\n", last(Scaled(), a));
}
