// A lambda outside of a body is found in the code around it, whatever the bodies there declare.

int added(int y = ((int a, int b, int c) => a + b + c)(1, 2, 3)) { int c = 10; let f = (int x) => x + y + c; return f(100); }
int twice(int y = (() => 2)(), int z = (() => (() => 3)())()) { let f = (int x) => x * y; let g = (int x) => f(x) + z; return g(10); }

struct Point
{
    int x = (() => 5)();
    static int count = ((int a) => a * a)(4);
    int y;
    __init(int y = ((int a) => a + 1)(6)) { let f = () => x + y; this.y = f(); }
    int moved(int by = ((int a, int b) => a - b)(9, 2)) { let f = (int k) => k * (this.y + by); return f(2); }
    static int all(int n = (() => 8)()) { int c = 1; let f = (int k) => k + n + c; return f(count); }
}
extension Point { int far(int by = (() => 1000)()) { let f = (int k) => k + x + by; return f(1); } }

interface IShape { int area(); int grown(int by = (() => 3)()) { let f = (int k) => area() * k + by; return f(2); } }
struct Square : IShape { int area() { return 16; } }

int counted<let N : int>(int y = ((int k) => k + 1)(N)) { let f = (int x) => x + y * N; return f(1); }
T chosen<T : IInteger>(T v, int y = (() => 4)()) { let f = (T x) => x + v; return f(T(y)); }

// What a lambda declares belongs to it, and not to the function.
int measured(int y = (() => { struct Size { int w; int h; int sum() { return w + h; } }; Size s = { 20, 22 }; return s.sum(); })())
{
    struct Size { int depth; };
    Size s = { 7 };
    let f = (int x) => x + y + s.depth;
    return f(100);
}

static int first = (() => 11)() + ((int a) => a)(1);
static int lists[] = { (() => 1)(), ((int a) => a + 1)(1) };

void main()
{
    int c = 1;
    let f = (int a, int b = ((int k, int l) => k * l)(6, 7)) => a + b + c;
    printf("%d %d %d\n", added(), added(1), twice());
    Point p = Point();
    printf("%d %d %d %d %d\n", p.x, p.y, p.moved(), Point.all(), p.far());
    printf("%d %d %d\n", Square().grown(), counted<5>(), chosen(6));
    printf("%d %d %d %d %d\n", measured(), first, lists[0], lists[1], f(1));
}
