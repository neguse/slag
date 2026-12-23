// Variables with arrays in structs, elements that are known only when the shader runs, and loops that change them.
struct Part
{
    float2 at;
    uint tags[3];
}

struct Whole
{
    Part parts[4];
    uint count;
}

StructuredBuffer<uint> input : register(t0);
RWStructuredBuffer<uint> output : register(u0);
cbuffer Constants : register(b0)
{
    uint4 whole;
    float4 real;
    row_major float3x4 matrix;
}

static const uint kPrimes[8] = { 2, 3, 5, 7, 11, 13, 17, 19 };
static uint calls = 0;

void add(inout Whole w, uint n)
{
    calls += 1;
    if (w.count >= 4)
        return;
    let k = w.count++;
    w.parts[k].at = float2(n, real[k]);
    for (uint t = 0; t < 3; t++)
        w.parts[k].tags[t] = kPrimes[(n + t) & 7];
}

uint sum(uint values[16], uint n)
{
    uint total = 0;
    for (uint k = 0; k < 16; k++)
    {
        if (k == n)
            continue;
        total = total * 31 + values[(k * 5 + n) & 15];
        if (total > 0xf0000000u)
            break;
    }
    return total;
}

uint choose(uint n)
{
    switch (n & 7)
    {
    case 0:
    case 1:
        return 10 + n;
    case 2:
        n *= 3;
    case 3:
        n += 1;
        break;
    case 5:
        for (;;)
        {
            n = n * 3 + 1;
            if ((n & 0x40) != 0)
                return n;
        }
    default:
        n ^= 0x55;
        break;
    }
    return n;
}

[shader("compute")]
[numthreads(3, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    Whole w = {};
    uint values[16];
    for (uint k = 0; k < 16; k++)
    {
        values[k] = input[k] ^ id.x;
        add(w, values[k]);
    }
    uint at = id.x * 32;
    let one = id.x % 3;
    output[at++] = calls;
    output[at++] = w.count;
    output[at++] = w.parts[input[id.x] & 3].tags[one];
    output[at++] = asuint(w.parts[input[id.x + 1] & 3].at.x + w.parts[one].at.y);
    output[at++] = sum(values, id.x * 7);
    let copy = w;
    w.parts[one].tags[whole.x % 3] = 77;
    for (uint p = 0; p < 4; p++)
        output[at++] = w.parts[p].tags[p % 3] + copy.parts[p].tags[(p + id.x) % 3];
    float3 v = real.xyz;
    v[whole.y % 3] = 8.0;
    output[at++] = asuint(v.x + v.y * v.z);
    float3x3 m = float3x3(matrix);
    m[one][whole.z % 3] = 0.25;
    output[at++] = asuint(m[one][0] + m[whole.y % 3][2]);
    for (uint n = 0; n < 8; n++)
        output[at++] = choose(n + id.x);
}
