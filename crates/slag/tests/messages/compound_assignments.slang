// The place on the left side of an operator that also changes it.
StructuredBuffer<int> given;
struct Meter { int count; property int half { get { return count / 2; } } }
[Flags] enum Marks { None, Bold, Thin }
enum Kind { First, Second }
int one() { return 1; }
Meter operator<<(Meter a, int b) { return { a.count << b }; }
void main(const int3 id)
{
    let fixed = 1;
    fixed += 1;
    given[0] += 1;
    one() += 1;
    id.x += 1;
    Meter meter = { 4 };
    meter.half += 1;
    meter.half++;
    int2 pair = 1;
    pair.xx += 1;
    int whole = 1;
    float3 wide = 1;
    whole += wide;
    whole += 2.5;
    bool set = true;
    set += 1;
    Marks marks = Marks::None;
    marks += 1;
    Marks::Bold |= Marks::Thin;
    whole += Meter;
    set++;
    bool2 several = false;
    --several;
    whole |= { 1, 2 };
    pair += { 1, 2, 3 };
}
void between(Kind kind, float share, uint many, bool set, Meter meter, float2x2 grid, float2 pair, int *place)
{
    share += kind;
    many += kind;
    many <<= kind;
    many <<= meter;
    meter <<= 2;
    kind += 1;
    kind += kind;
    share |= 1;
    share |= share;
    share += grid;
    pair *= grid;
    pair += float3(1);
    share += meter;
    meter += meter;
    set += meter;
    place *= 2;
    place += share;
    place |= 1;
}
T sum<T : IFloat>(T a, vector<T, 2> b, int c) { a += c; b += b; b += 1; return a; }
