// A call that leaves out its first argument calculates the default once, with everything that it does.

static int calls = 0;

int next()
{
    calls += 1;
    return calls;
}

int first(int x = next()) { return x * 10; }
int both(int x = next(), int y = next()) { return x * 10 + y; }
int generic<T>(int x = next()) { return x * 10 + sizeof(T); }

struct Made
{
    int v;
    __init(int x = next()) { v = x; }
    int method(int x = next()) { return x * 100 + v; }
    static int fixed(int x = next()) { return x * 1000; }
}

void main()
{
    printf("%d %d\n", first(), calls);
    printf("%d %d\n", both(), calls);
    printf("%d %d\n", first() + first() * 2, calls);
    printf("%d %d\n", generic<int>(), calls);
    Made m = Made();
    printf("%d %d\n", m.v, calls);
    printf("%d %d\n", m.method(), calls);
    printf("%d %d\n", Made.fixed(), calls);
}
