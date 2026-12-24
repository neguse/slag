// The place on the left side of an operator that also changes it.
StructuredBuffer<int> given;
struct Meter { int count; property int half { get { return count / 2; } } }
[Flags] enum Marks { None, Bold, Thin }
int one() { return 1; }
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
}
