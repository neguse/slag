struct Needs { int a; __init(int x) { a = x; } }
struct Written : Needs
{
    int c;
    __init() { c = 1; }
    __init(int x)
    {
        a = x;
        c = 2;
    }
}
struct Promised : Needs, IDefaultInitializable { int c = 3; }
struct Middle : Needs { int m = 4; }
struct Below : Middle { int c = 5; }

RWStructuredBuffer<int> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void run()
{
    Written written = Written();
    Written other = Written(3);
    Promised promised;
    Below below = {};
    result[0] = written.c + other.a + promised.c + below.c;
}
