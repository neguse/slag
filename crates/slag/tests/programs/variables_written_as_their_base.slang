// A function that writes to a struct also takes a variable of a struct that inherits from it. It only changes the part that it knows.
struct Base { int x; }
struct Middle : Base { int y; }
struct Top : Middle { int z; }
struct Holder { Middle part; int rest; }
struct Taker
{
    int n;
    __init(inout Base b) { n = b.x; b.x = 0; }
    void give(inout Base b) { b.x += n; }
}
extension Base { [mutating] void twice() { x *= 2; } }

static Middle kept;

void set(out Base b) { b.x = 5; }
void add(inout Base b, int n) { b.x += n; }
void refer(__ref Base b) { b.x += 1000; }
void generic<T : IInteger>(inout Base b, T n) { b.x += n.toInt(); }
void double(inout Base b) { b.twice(); }
void both(inout Base a, inout Base b) { Base t = a; a = b; b = t; }
void through(inout Middle m) { double(m); m.y += m.x; }
void operator+=(inout Base b, int n) { b.x += n; }

// The nearest struct wins, and a function that only reads is no nearer than one that writes.
int nearest(inout Base b) { b.x = 1; return 1; }
int nearest(inout Middle m) { m.y = 1; return 2; }
int reads(inout Base b) { b.x = 1; return 1; }
int reads(Middle m) { return 2; }
int any(inout Base b) { b.x = 1; return 1; }
int any<T>(inout T t) { return 2; }

void show(Middle m)
{
    printf("%d %d\n", m.x, m.y);
}

void main()
{
    Middle m;
    set(m);
    m.y = 2;
    show(m);
    add(m, 10);
    show(m);
    refer(m);
    show(m);
    generic(m, 3);
    show(m);

    Top t = { 1, 2, 3 };
    add(t, 10);
    through(t);
    printf("%d %d %d\n", t.x, t.y, t.z);

    Middle list[3] = { { 1, 2 }, { 3, 4 }, { 5, 6 } };
    for (int i = 1; i < 3; i++)
        add(list[i], 10 * i);
    both(list[0], list[2]);
    for (int i = 0; i < 3; i++)
        show(list[i]);

    kept.x = 7;
    kept.y = 8;
    add(kept, 10);
    show(kept);

    Holder h = { { 1, 2 }, 3 };
    add(h.part, 10);
    h.part += 100;
    printf("%d %d %d\n", h.part.x, h.part.y, h.rest);

    Taker taker = Taker(m);
    taker.give(t);
    printf("%d %d %d %d\n", taker.n, m.x, m.y, t.x);

    Middle n = { 7, 8 };
    printf("%d %d %d\n", nearest(n), reads(n), any(n));
    show(n);
}
