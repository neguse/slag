// A texture buffer is read as texels of four integers, whatever the size of its numbers is.
struct Pair
{
    half4 a;
    int16_t3 b;
    uint16_t c;
}
struct Table
{
    float3 color;
    half weight;
    int16_t shift;
    uint2 counts;
    double large;
    Pair pairs[2];
}

TextureBuffer<Table> table : register(t2);
RWStructuredBuffer<uint> output : register(u0);

void put(inout uint at, uint v) { output[at++] = v; }
void put(inout uint at, float v) { output[at++] = asuint(v); }

[shader("compute")]
[numthreads(2, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    uint at = id.x * 32;
    put(at, table.color.y);
    put(at, float(table.weight));
    put(at, uint(int(table.shift)));
    put(at, table.counts.y);
    put(at, uint(bit_cast<uint64_t>(table.large) >> 32));
    Pair p = table.pairs[id.x & 1];
    for (int k = 0; k < 4; k++)
        put(at, float(p.a[k]));
    for (int k = 0; k < 3; k++)
        put(at, uint(int(p.b[k])));
    put(at, uint(p.c));
    // Only the running shader knows which half of a word this is.
    put(at, float(table.pairs[1].a[id.x]));
}
