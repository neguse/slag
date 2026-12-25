// targets: spirv glsl metal
// An optional of a pointer is the pointer in memory, so a host writes an address or 0 and nothing else.
struct Paint
{
    float2 uv;
    int count;
}

struct Held
{
    float first;
    Optional<Paint*> paint;
    float last;
}

uniform Optional<Paint*> loose;
uniform Optional<int*> beside;
ConstantBuffer<Held> block;
StructuredBuffer<Held> held;
RWStructuredBuffer<Held> kept;
RWStructuredBuffer<float> result;

Optional<Paint*> find(uint i)
{
    if (held[i].last > 0)
        return held[i].paint;
    return none;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void compute_main(uint3 id : SV_DispatchThreadID)
{
    float sum = 0;
    if (let paint = loose)
        sum += paint.uv.x;
    if (let number = beside)
        sum += *number;
    if (let paint = block.paint)
        sum += paint.uv.y + block.last;
    let found = find(id.x);
    if (found.hasValue)
        sum += found.value.count;

    Held one = { sum, none, 2 };
    kept[0] = one;
    one.paint = found;
    kept[1] = one;
    result[id.x] = sum;
}
