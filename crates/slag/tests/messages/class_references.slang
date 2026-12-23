// References to objects that may not have been set where something uses them.
class Counter { int value = 3; }
struct Pair { Counter first; Counter second; int count; }
int use(Counter c) { return c.value; }
int both(Pair p) { return p.first.value + p.second.value; }
void replace(inout Counter c) { c = new Counter(); }
void give(out Counter c) { c = new Counter(); }

int accepted(bool flag, Counter a)
{
    Counter c;
    if (flag) c = a; else give(c);
    Pair p;
    p.second = a;
    p.first = p.second;
    Counter d;
    while (true) { d = a; if (flag) break; }
    Counter all[2];
    all = { a, a };
    Counter unused;
    return use(c) + both(p) + use(d) + all[1].value;
}
int branch(bool flag, Counter a)
{
    Counter c;
    if (flag) c = a;
    return use(c);
}
int loop(int n, Counter a)
{
    Counter c;
    for (int i = 0; i < n; i++) c = a;
    return c.value;
}
int choice(int n, Counter a)
{
    Counter c;
    switch (n) { case 0: c = a; break; case 1: break; default: c = a; }
    return c.value;
}
int field(Counter a)
{
    Pair p;
    p.first = a;
    p.count = p.first.value;
    return both(p) + p.second.value;
}
int elements(Counter a)
{
    Counter all[2];
    all[0] = a;
    return all[1].value;
}
void changed() { Counter c; replace(c); }
void early(out Counter c, bool flag) { if (flag) return; c = new Counter(); }
void never(out Pair p) { p.first = new Counter(); }
void reads(out Counter c) { use(c); c = new Counter(); }

class Holder
{
    Pair pair;
    Counter counter;
    int total() { return both(pair); }
    __init(bool flag) { if (flag) return; pair = { new Counter(), new Counter(), 0 }; counter = new Counter(); }
    __init(int n) { counter.value = n; counter = new Counter(); n = total(); pair.first = counter; }
    __init(Counter c) { counter = c; pair = { c, c, 1 }; total(); }
}
struct Plain
{
    Counter counter;
    int count;
    int get() { return count; }
    __init() { count = 1; count = get(); }
}
