// Numbers of all sizes, and the operations that DXIL has no instruction for.
struct Mixed
{
    half small;
    int16_t short;
    double large;
    int64_t long;
    float3 vector;
    bool flag;
}

StructuredBuffer<uint> input : register(t0);
RWStructuredBuffer<uint> output : register(u0);
cbuffer Constants : register(b0)
{
    uint4 whole;
    float4 real;
    row_major float3x4 matrix;
}

void put(inout uint at, uint v) { output[at++] = v; }
void put(inout uint at, float v) { output[at++] = asuint(v); }
void put(inout uint at, uint64_t v)
{
    put(at, uint(v));
    put(at, uint(v >> 32));
}

Mixed mix(uint seed, float by)
{
    Mixed m;
    m.small = half(by) * half(seed & 7);
    m.short = int16_t(int16_t(seed) - 5);
    m.large = double(by) * seed + 0.1l;
    m.long = int64_t(int(seed)) * 0x100000001ll - m.short;
    m.vector = float3(by, seed & 0xffff, -by);
    m.flag = (seed & 2) != 0;
    return m;
}

[shader("compute")]
[numthreads(2, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    uint at = id.x * 48;
    Mixed m = mix(input[id.x], real[id.x]);
    put(at, float(m.small));
    put(at, uint(int(m.short)));
    put(at, bit_cast<uint64_t>(m.large));
    put(at, uint64_t(m.long));
    put(at, uint64_t(m.long / 7));
    put(at, uint64_t(m.long % 1000));
    put(at, uint64_t(m.long) >> (id.x + 30));
    put(at, uint(m.flag));
    put(at, uint(m.large > 100.0l));
    let v = mul(float3x3(matrix), m.vector.yxz);
    put(at, v.x);
    put(at, v.y);
    put(at, dot(v, m.vector));
    put(at, float(m.long));
    put(at, uint(int(whole.x) / (int(input[3]) | 1)));
    put(at, uint(int(whole.y) % -7));
    put(at, countbits(whole.x));
    put(at, firstbithigh(whole.y));
    put(at, firstbitlow(whole.z));
    put(at, reversebits(whole.x));
    put(at, uint(firstbithigh(-int(id.x) * 300)));
    put(at, f32tof16(real.x));
    put(at, f16tof32(0x3c01 + id.x));
    put(at, uint(int(real.w)));
    put(at, round(real.y));
    put(at, frac(real.z));
    put(at, uint(asint(input[4]) >> (id.x + 3)));
    uint high, low;
    high = uint((uint64_t(input[5]) * uint64_t(input[6])) >> 32);
    low = input[5] * input[6];
    put(at, high ^ low);
    put(at, uint(isnan(real.x / (real.x - real.x))));
    put(at, saturate(real.w));
    put(at, uint(whole.w << (id.x + 33)));
}
