// Values whose type is an interface.

interface IPart
{
    int bar();
}

interface IThing
{
    associatedtype Part : IPart;
    Part make(int x);
    int take(Part part);
    static int number();
    int get();
    This next();
    int with(This other);
    [mutating] void change(int by);
    property int value { get; set; }
    __subscript(int i) -> int { get; set; }
}

struct Whole : IThing
{
    int v;
    struct Part : IPart
    {
        int q;
        int bar() { return q; }
    };
    Part make(int x) { return { x + v }; }
    int take(Part part) { return part.q * 2; }
    static int number() { return 7; }
    int get() { return v; }
    This next() { return { v + 1 }; }
    int with(This other) { return v * 10 + other.v; }
    [mutating] void change(int by) { v += by; }
    property int value { get { return v; } set { v = newValue; } }
    __subscript(int i) -> int { get { return v + i; } set { v = newValue + i; } }
}

struct Broken : IThing
{
    float w;
    struct Part : IPart
    {
        float3 q;
        int bar() { return int(q.x); }
    };
    Part make(int x) { return { float3(x + w) }; }
    int take(Part part) { return int(part.q.y * 3); }
    static int number() { return 8; }
    int get() { return int(w); }
    This next() { return { w + 2 }; }
    int with(This other) { return int(w * 10 + other.w); }
    [mutating] void change(int by) { w -= by; }
    property int value { get { return int(w); } set { w = newValue * 2; } }
    __subscript(int i) -> int { get { return int(w) - i; } set { w = newValue - i; } }
}

struct Holder { IThing thing; };

int get<T : IThing>(T t) { return t.get(); }
int sum<T : IThing>(T a, T b) { return a.get() + b.get(); }

void test(IThing start)
{
    IThing changing = start;
    let fixed = changing;

    // What one use of a fixed value gives fits into the next one.
    printf("%d %d\n", fixed.take(fixed.make(1)), fixed.with(fixed.next()));
    printf("%d %d\n", get(changing), sum(fixed, fixed));
    printf("%d %d\n", fixed.make(2).bar(), changing.number());
    IPart part = changing.make(9);
    var own = fixed.make(3);
    own = fixed.make(4);
    printf("%d %d\n", part.bar(), own.bar());

    changing.change(3);
    printf("%d\n", changing.get());
    changing.value = 4;
    printf("%d\n", changing.get());
    changing[3] = 5;
    printf("%d\n", changing.get());
    changing.value += 2;
    changing[1]++;
    ++changing[2];
    printf("%d %d\n", changing.value, changing[1]);
    printf("%d\n", start.get());

    Holder holder = { start };
    let copy = holder;
    holder.thing.change(5);
    holder.thing.value *= 2;
    printf("%d %d %d\n", holder.thing.value, holder.thing[1], copy.thing.make(2).bar());
}

void main()
{
    Whole whole = { 3 };
    Broken broken = { 5 };
    test(whole);
    test(broken);
    int n = whole.v;
    IThing either = whole;
    if (n > 2)
        either = broken;
    test(either);
}
