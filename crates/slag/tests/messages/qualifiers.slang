// Words that say something about memory which threads share.

globallycoherent RWStructuredBuffer<uint> values;
struct Item
{
    globallycoherent uint seen;
    volatile uint count;
    static restrict uint other;
    globallycoherent uint get() { return seen; }
}
RWStructuredBuffer<Item> items;
volatile RWStructuredBuffer<uint> changing;
static volatile uint own;
globallycoherent typedef uint Number;

uint use(globallycoherent RWTexture2D<uint> a, readonly RWTexture2D<uint> b, restrict uint c)
{
    globallycoherent uint x = c;
    static volatile uint y;
    return x + y + a[uint2(0)] + b[uint2(0)];
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    values[0] = own + changing[0] + items[0].get();
}
