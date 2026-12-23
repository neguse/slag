// Fields that share the bits of one integer.
interface IPair { property uint a { get; set; } property int b { get; } }
struct Pair : IPair
{
    uint a : 4;
    int b : 6;
    int y;
    [mutating] void set(int v) { a = v; b = -v; this.b += 1; }
    int sum() { return a + b; }
}
struct Wide
{
    uint8_t a : 3;
    uint b : 5;
    uint c : 28;
    uint64_t d : 60;
    int64_t e : 4;
    int f;
    uint16_t g : 9;
    int16_t h : 9;
}
struct Split { uint a : 4; uint gap : 0; int b : 4; }
struct Tagged<T> { uint a : 4; T t; int c : 4; __init(T v) { t = v; c = -1; } }
void bump(inout uint x, out int y) { x += 1; y = 9; }
uint use<T : IPair>(inout T t) { t.a = t.a + 2; return t.a + t.b; }
void main()
{
    Pair p = { 7 };
    printf("%u %d %d\n", p.a, p.b, p.y);
    p.set(5);
    printf("%u %d %d\n", p.a, p.b, p.sum());
    bump(p.a, p.b);
    printf("%u %d\n", p.a, p.b);
    p.a++;
    ++p.b;
    p.a <<= 2;
    printf("%u %d\n", p.a, p.b);
    int before = p.b--;
    int cut = (p.a = 99);
    printf("%d %d %d %d\n", before, p.b, cut, p.y);
    printf("%u %u\n", use(p), p.a);
    Pair two[2] = { p, p };
    two[1].a = 100;
    two[1].b = 100;
    printf("%u %d %u\n", two[1].a, two[1].b, two[0].a);

    Wide w = {};
    w.a = 9; w.b = 33; w.c = 0xfffffff; w.d = 0x1234567890abcdefull; w.e = 13; w.f = 7; w.g = 0x3ff; w.h = 0x55;
    printf("%u %u %u %llu %lld %d %u %d\n", (uint)w.a, w.b, w.c, w.d, w.e, w.f, (uint)w.g, (int)w.h);
    w.d = 0;
    printf("%llu %lld %d\n", w.d, w.e, w.f);

    Split s;
    s.b = -8;
    s.gap = 5;
    printf("%u %d\n", s.gap, s.b);
    Tagged<float> t = Tagged<float>(1.5);
    printf("%u %f %d\n", t.a, t.t, t.c);
}
