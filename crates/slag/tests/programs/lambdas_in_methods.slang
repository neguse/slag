// A lambda in a method only takes `this` with it when it uses the value, so the others are functions.
int apply(functype(int) -> int f, int x) { return f(x); }
int twice(int x) { return x * 2; }
static const int ten = 10;

struct Counter<let N : int>
{
    typealias Number = int;
    int start;
    __init(int x) { start = apply((int a) => a + 1, x); }
    int plain() { return apply((int a) => a + 1, start); }
    int outside() { return apply((int a) => twice(a) + ten, start); }
    int generic() { return apply((int a) => a * N, start); }
    int named() { return apply((Number a) => a - 1, start); }
    int own() { return apply((int start) => start, 7); }
    property int read { get { return apply((int a) => -a, start); } }
    int uses(int x) { let f = (int a) => a + start + x; return f(1); }
}
extension int { int more() { return apply((int a) => a + 5, this); } }
interface IShape { int area(); int half() { return apply((int a) => a / 2, area()); } }
struct Square : IShape { int area() { return 16; } }

void main()
{
    Counter<3> c = Counter<3>(4);
    printf("%d %d %d %d %d\n", c.start, c.plain(), c.outside(), c.generic(), c.named());
    printf("%d %d %d\n", c.own(), c.read, c.uses(20));
    printf("%d %d\n", (2).more(), Square().half());
}
