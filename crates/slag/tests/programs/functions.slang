// Functions that are announced before they are defined.
int later(int a, int b = 5);
int generic<T : IArithmetic>(T a, T b);
int size(int a[]);
void split(int whole, out int tens, out int ones);

int calls()
{
    int t, o;
    split(47, t, o);
    int three[3] = { 1, 2, 3 };
    return later(1) + later(1, 1) + generic(2.0, 3.0) * 10 + size(three) * 100 + t * 1000 + o * 10000;
}

int later(int a, int b) { return a * 2 + b; }
int generic<T : IArithmetic>(T a, T b) { return 7; }
int size(int a[]) { return a.getCount(); }
// `const` says nothing about a parameter that is a copy.
void split(const int whole, out int tens, out int ones)
{
    tens = whole / 10;
    ones = whole % 10;
}

struct Counter
{
    int n;
    int next();
    int twice() { return next() + next(); }
    [mutating] void add(int k) { n += k; }
    int next() { return n + 1; }
}

// A constructor may leave early, with or without another value for the object.
struct Range
{
    int first, last;
    __init(int one)
    {
        first = one;
        last = one;
        if (one > 5)
            return;
        last = 5;
    }
    __init(int a, int b)
    {
        if (a > b)
            return Range(b);
        first = a;
        last = b;
    }
}

static int touched = 0;
int touch() { return ++touched; }

void main()
{
    printf("%d\n", calls());
    Counter c = { 3 };
    c.add(1);
    printf("%d\n", c.twice());
    Range a = Range(3), b = Range(9), d = Range(8, 2), e = Range(1, 4);
    printf("%d-%d %d-%d %d-%d %d-%d\n", a.first, a.last, b.first, b.last, d.first, d.last, e.first, e.last);
    (void)touch();
    (void)(touched > 0 ? touch() : 0);
    printf("%d\n", touched);
}
