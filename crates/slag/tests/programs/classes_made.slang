// When objects are made, and what variables and fields hold before that.
class Made
{
    int v;
    __init() { v = 5; printf("made\n"); }
    __init(int x) { v = x; }
    __init(int x, int y) { v = 1; this = new Made(y); v += x; this.v += 100; }
    __init(float x) { Made o = new Made(); o.v = int(x) * 2; return o; }
}
class Outer { Made c; __init(Made a) { c = a; } }
struct Holder { Made c; __init(Made a) { c = a; } }
struct Plain { Made c; }
class Spare { Optional<Spare> next; int k = 2; }
static Made shared = new Made(40);
void give(out Made c) { c = new Made(8); }
Made pick(bool first, Made a, Made b)
{
    Made c;
    if (first) c = a; else c = b;
    return c;
}
void main()
{
    Made a;
    printf("no object yet\n");
    a = new Made();
    Outer o = new Outer(a);
    Holder s = Holder(a);
    printf("%d %d\n", o.c.v, s.c.v);
    Made b;
    give(b);
    Plain t = { b };
    pick(false, a, b).v++;
    pick(true, a, b).v--;
    printf("%d %d %d\n", a.v, b.v, t.c.v);
    Optional<Made> e;
    Optional<Made> pair[2] = {};
    printf("%d %d\n", e.hasValue ? 1 : 0, pair[1].hasValue ? 1 : 0);
    Made two = new Made(1, 2);
    Made half = new Made(1.5);
    printf("%d %d\n", two.v, half.v);
    shared.v++;
    printf("%d\n", shared.v);
    Spare x = new Spare();
    x.next = x;
    x.next.value.next.value.k = 7;
    printf("%d\n", x.k);
}
