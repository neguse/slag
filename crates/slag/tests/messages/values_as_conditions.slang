// What becomes a truth value by itself, and what has to be compared first.
struct Meter { float v; }
struct Flag { int v; }
Flag operator&&(Flag a, Flag b) { return a; }
enum Kind { First, Second }

int choose(Meter m, Texture2D t, Kind kind, int *p, float x, float2 pair, int2 list[2])
{
    if (m) return 1;
    while (t) {}
    for (; list;) {}
    do {} while (m);
    bool a = !m;
    bool b = m && t;
    bool c = m || x;
    let d = m ? 1 : 2;
    let e = m ? t : t;
    // These are numbers, so they are true unless they are zero.
    if (kind && p) return 2;
    bool f = !x;
    bool2 g = pair && pair;
    return x ? 3 : 4;
}
bool own(Flag a, Meter b)
{
    let c = a && a;
    return a && b;
}
