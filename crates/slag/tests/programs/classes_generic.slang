// Classes that conform to interfaces, that belong to generic structs, and that refer to each other.
interface ICount { [mutating] void add(int n); int get(); property int twice { get; set; } static int kind(); int more() { return get() + 1000; } }
class Counter : ICount
{
    int v = 1;
    void add(int n) { v += n; }
    int get() { return v; }
    property int twice { get { return v * 2; } set { v = newValue / 2; } }
    static int kind() { return 7; }
}
struct Plain : ICount
{
    int v;
    [mutating] void add(int n) { v += n; }
    int get() { return v; }
    property int twice { get { return v * 2; } [mutating] set { v = newValue / 2; } }
    static int kind() { return 8; }
}
int use<T : ICount>(inout T x) { x.add(5); x.twice += 10; return x.get() * T.kind(); }
int use2<T : ICount>(T x) { T y = x; y.add(5); y.twice = 40; return x.get() * T.kind() + x.more(); }
struct Outer<T> { class Box { T value; int n = 2; __init(T v) { value = v; } T get() { return value; } void set(T v) { value = v; n++; } }; }
class Node { int v; Optional<Node> next; __init(int x) { v = x; next = none; } }
struct Holder { Counter c; int k; }
extension Counter { int half() { return v / 2; } void clear() { v = 0; } }
struct Two<T : ICount> { class Pair { T a; T b; __init(T x, T y) { a = x; b = y; } int sum() { return a.get() + b.get(); } void bump() { a.add(1); } }; }
int sumList(Optional<Node> first) { int s = 0; Optional<Node> at = first; while (at.hasValue) { Node n = at.value; s += n.v; at = n.next; } return s; }
void main()
{
    Counter c = new Counter();
    int r = use(c);
    printf("%d %d\n", r, c.v);
    r = use2(c);
    printf("%d %d\n", r, c.v);
    Plain p = { 3 };
    r = use(p);
    printf("%d %d\n", r, p.v);
    r = use2(p);
    printf("%d %d\n", r, p.v);
    Outer<float>.Box b = new Outer<float>.Box(1.5);
    b.set(b.get() * 3);
    printf("%f %d\n", b.value, b.n);
    let bc = new Outer<Counter>.Box(c);
    bc.value.add(100);
    bc.get().v++;
    printf("%d\n", c.v);
    Optional<Node> list = none;
    for (int i = 0; i < 5; i++) { Node n = new Node(i * i); n.next = list; list = n; }
    printf("%d\n", sumList(list));
    Holder h = { c, 4 };
    Holder g = h;
    g.c.v = 12; g.k = 5;
    printf("%d %d %d\n", h.c.v, h.k, c.half());
    h.c.clear();
    printf("%d\n", c.get());
    let q = new Two<Counter>.Pair(c, new Counter());
    q.bump(); q.a.add(2);
    printf("%d %d\n", q.sum(), c.v);
    Counter arr[3] = { c, q.b, new Counter() };
    for (int i = 0; i < 3; i++) arr[i].add(i * 10);
    printf("%d %d %d\n", c.v, q.b.v, arr[2].v);
}
