// A list with one value is as explicit as a cast for a number. An enum takes a number only in a cast of a list.
enum Kind { First, Second = 5 }
enum Small : uint8_t { Low, High = 200 }
[Flags] enum Bits { One, Two, Both = 3 }
struct Made { int v; __init(int x) { v = x + 1; } }
struct Holds { Kind k; int n; float f; }
struct Empty { }
struct Pair { int a; float b; }

T same<T>(T x) { T y = { x }; return y; }
T first<T : IInteger>(T x) { T y = { x }; return y; }
int number(int x) { return x; }

void main()
{
    float f = 2.75;
    int i = 7;
    int a = { f };
    uint b = { f + 1 };
    bool c = { i };
    half d = { i };
    int e = { Kind.Second };
    printf("%d %d %d %f %d\n", a, int(b), int(c), float(d), e);
    int numbers[2] = { { f }, { f + 2 } };
    Pair pair = { { f }, { i } };
    printf("%d %d %d %f %d\n", numbers[0], numbers[1], pair.a, pair.b, number({ f }));
    float flag = { true };
    int deep = { { f } };
    printf("%f %d\n", flag, deep);

    Kind k = { Kind.Second };
    Kind zero = {};
    Kind two[2] = { { Kind.Second }, {} };
    Holds holds = { { Kind.Second }, 3, 4 };
    printf("%d %d %d %d %d %d\n", int(k), int(zero), int(two[0]), int(two[1]), int(holds.k), holds.n);
    printf("%d %d %d\n", int((Kind){ i }), int((Small){ 200 }), int((Bits){ 2 }));
    printf("%d %d %d\n", int(Kind({ 5 })), int(Kind({ f })), int(Small({ Small.High })));

    printf("%d %f %d %d\n", same(i), same(f), int(same(Kind.Second)), first(i));
    printf("%d %f\n", same(pair).a, same(float2(1, f)).y);

    Empty nothing = (Empty)'a';
    printf("%d\n", same(Made(i)).v);
}
