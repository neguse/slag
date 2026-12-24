// Structs with methods, constructors, properties, subscripts and a base.
struct Base
{
    int id = 3;
    int twice() { return id * 2; }
}
struct Box : Base
{
    float2 size;
    static int made = 0;
    __init(float w, float h) { size = float2(w, h); made++; }
    float area() { return size.x * size.y; }
    [mutating] void grow(float by) { size *= by; }
    property float width
    {
        get { return size.x; }
        set { size.x = newValue; }
    }
    __subscript(int i) -> float
    {
        get { return size[i]; }
        set { size[i] = newValue; }
    }
    static Box unit() { return Box(1, 1); }
}
struct Grid
{
    int cells[4];
    int asked = 0;
    __subscript(int i) -> int
    {
        get { return cells[i]; }
        [mutating] ref { asked++; return cells[i]; }
    }
}
struct Tint
{
    float4 color;
    property float green { get { return color.y; } [mutating] ref { return color.y; } }
}
struct Counter { int n; __init() { n = 5; } }
struct Holder
{
    Counter counter;
    int more = 2;
    __init(int by) { more += by; }
}
void bump(inout int x) { x += 100; }
void bump_again(in out int x) { x += 1000; }
public struct Shown { public int seen; internal int hidden = 7; }
void main()
{
    Box b = Box(2, 3);
    b.grow(2);
    b.width += 1;
    b[1] = 10;
    printf("%g %g %g %d\n", b.area(), b.width, b[1], b.twice());
    Box copy = b;
    copy.width = 0;
    copy.id = 5;
    printf("%g %d %d\n", b.width, copy.twice(), b.id);
    Box u = Box.unit();
    printf("%g %d\n", u.area(), Box.made);
    Holder h = Holder(3);
    printf("%d %d\n", h.counter.n, h.more);
    Grid g;
    for (int i = 0; i < 4; i++) g.cells[i] = i;
    g.asked = 0;
    g[2] = 7;
    bump(g[3]);
    printf("%d %d %d\n", g[2], g[3], g.asked);
    bump_again(g.asked);
    Shown some = { 1 };
    printf("%d %d %d\n", g.asked, some.seen, some.hidden);
    Tint tint = { float4(1, 2, 3, 4) };
    tint.green += 5;
    printf("%f %f\n", tint.color.y, tint.color.x);
}
