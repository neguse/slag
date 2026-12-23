// A variable of a type that conforms to `IDefaultInitializable` has a value without an initial one.
struct Point : IDefaultInitializable { int x; int y = 5; }
struct Fields { int x; }
struct Nested : IDefaultInitializable { Fields f; int a[2]; }
struct Pair<T> : IDefaultInitializable { T first; int second = 7; }
struct Made : IDefaultInitializable { int x; __init() { x = 9; } }

T start<T : IDefaultInitializable>() { T v; return v; }

int partly(bool c)
{
    Point p;
    if (c)
        p.x = 1;
    return p.x + p.y;
}

void main()
{
    Point p;
    printf("%d %d\n", p.x, p.y);
    Nested n;
    printf("%d %d %d\n", n.f.x, n.a[0], n.a[1]);
    Pair<int> i;
    printf("%d %d\n", i.first, i.second);
    Made m;
    printf("%d\n", m.x);
    Point g = start<Point>();
    printf("%d %d\n", g.x, g.y);
    printf("%d %d\n", partly(true), partly(false));
}
