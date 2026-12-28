// The operators on truth values give the type of their operands.
enum Mode
{
    Off,
    On,
    Auto,
}
int which(bool x) { return 1; }
int which(int x) { return 2; }
int which(uint x) { return 3; }
int which(float x) { return 4; }
int which(Mode x) { return 5; }
int which(int2 x) { return 6; }
int which(uint2 x) { return 7; }
int which(bool2 x) { return 8; }

T no<T : __BuiltinLogicalType>(T x) { return !x; }
bool changes(inout int x) { x++; return true; }

void main()
{
    int i = 5;
    uint u = 6;
    float f = 2;
    Mode m = Mode.Auto;
    int2 v = { 3, 0 };
    printf("%d %d %d %d %d %d\n", which(!i), which(!u), which(!f), which(!m), which(!v), which(!(v == 3)));
    printf("%d %d %d %d\n", which(i && i), which(v && v), which(v || uint2(1)), which(v && bool2(true)));
    printf("%d %d %d\n", !i, !!u, int(!m));
    int2 w = v && int2(2, 2);
    int2 o = v || int2(0, 4);
    printf("%d %d %d %d\n", w.x, w.y, o.x, o.y);
    printf("%d %d %d\n", no(7), no(0u), int(no(false)));
    int n = 0;
    bool first = i == 0 && changes(n);
    bool second = i == 5 || changes(n);
    printf("%d %d %d\n", int(first), int(second), n);

    // What they give for a constant is known when the program is compiled.
    static_assert(!Mode.Off, "off");
    static_assert(int(!Mode.Auto) == 0 && (Mode.Auto && Mode.Auto) == Mode.On, "on");
    static_assert(!5 == 0 && !0u == 1, "numbers");
}
