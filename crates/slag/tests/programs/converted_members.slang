// What a type has may differ in its types from what an interface asks for, as long as a call or an assignment accepts it.
interface ISized { property int size { get; } }
interface IResizable { property int size { get; set; } }
interface IRow { __subscript(int index) -> int { get; } }
interface ITable { __subscript(int index) -> int { get; set; } }
interface IAdding { static int add(This a, int b); }

int sizeOf<T : ISized>(T t) { return t.size; }
int resize<T : IResizable>(inout T t, int by)
{
    t.size = t.size + by;
    t.size += by;
    return t.size;
}
int at<T : IRow>(T t, int i) { return t[i]; }
int put<T : ITable>(inout T t, int i, int value)
{
    t[i] = value;
    t[i] += 1;
    return t[i];
}
int add<T : IAdding>(T t, int by) { return T.add(t, by); }

struct Byte : IResizable { uint8_t size; }
struct Length : IResizable { float size; }
struct Doubled : IResizable
{
    uint half;
    property uint size
    {
        get { return half * 2; }
        set { half = newValue / 2; }
    }
}
struct Counted : ISized { static uint size = 7; }

struct Row : ITable
{
    float items[4];
    __subscript(uint i) -> float
    {
        get { return items[i]; }
        set { items[i] = newValue + 0.5; }
    }
    // This one takes two numbers, so the interface does not mean it.
    __subscript(int i, int j) -> float { get { return items[i] * items[j]; } }
}
struct Fixed : IRow { int items[4]; __subscript(uint i) -> int { get { return items[i]; } } }
extension float3 : ITable {}
extension Array<int, 3> : IRow {}

struct Number : IAdding
{
    int value;
    int add(uint by) { return value + int(by); }
}

struct Base
{
    float size;
    float items[4];
    __subscript(uint i) -> float
    {
        get { return items[i]; }
        set { items[i] = newValue; }
    }
}
struct Derived : Base, IResizable, ITable { int other; }

// What an extension adds counts like what the type has itself.
struct Late : ISized {}
extension Late { property uint size { get { return 9; } } }

void main()
{
    Byte b = { uint8_t(250) };
    printf("%d %d\n", resize(b, 4), int(b.size));
    Length l = { 1.75 };
    printf("%d %f\n", resize(l, 2), l.size);
    Doubled d = { 5 };
    printf("%d %d\n", resize(d, 3), d.half);
    Counted c = {};
    printf("%d\n", sizeOf(c));

    Row r = { { 1.5, 2.5, 3.5, 4.5 } };
    int i = 2;
    // The index is an 'int', so the interface has the better subscript even here.
    printf("%d %f %d %f\n", put(r, 1, 10), r.items[1], r[1], r[i, 0]);
    Fixed f = { { 3, 5, 7, 9 } };
    printf("%d %d\n", at(f, 3), f[uint(i)]);
    float3 v = float3(1.5, 2.5, 3.5);
    printf("%d %f\n", put(v, 2, 20), v.z);
    int a[3] = { 4, 6, 8 };
    printf("%d\n", at(a, 1));

    Number n = { 30 };
    printf("%d\n", add(n, 12));
    Derived e = {};
    e.size = 2.25;
    printf("%d %f\n", resize(e, 5), e.size);
    printf("%d %f\n", put(e, 3, 8), e.items[3]);
    Late t = {};
    printf("%d\n", sizeOf(t));
    IRow row = f;
    printf("%d\n", row[0]);
}
