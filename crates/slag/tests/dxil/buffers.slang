// Buffers of all kinds, with elements that are larger than one load.
struct Large
{
    float3 a;
    uint b;
    float4x3 m;
    uint2 c[3];
}

StructuredBuffer<uint> input : register(t0);
RWStructuredBuffer<uint> output : register(u0);
RWStructuredBuffer<Large> large : register(u1);
RWByteAddressBuffer bytes : register(u2);
ByteAddressBuffer fixed : register(t1);
cbuffer Constants : register(b0)
{
    uint4 whole;
    float4 real;
    row_major float3x4 matrix;
}

float total(Large l)
{
    float sum = dot(l.a, 1.0);
    for (int r = 0; r < 4; r++)
        sum += dot(l.m[r], real.xyz) * (r + 1);
    return sum + l.b + l.c[1].y;
}

[shader("compute")]
[numthreads(2, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    Large l = large[id.x];
    l.b = input[id.x] & 0xff;
    l.m[whole.x & 3] = real.yzw;
    l.c[id.x % 3] = uint2(id.x, whole.y);
    large[id.x + 4] = l;
    large[id.x].c[2].x = 99;
    uint count, stride;
    large.GetDimensions(count, stride);
    uint at = id.x * 16;
    output[at++] = asuint(total(l));
    output[at++] = count * 1000 + stride;
    output[at++] = asuint(large[id.x].m[1][id.x % 3]);
    bytes.Store3(id.x * 64, uint3(1, 2, 3) * (id.x + 1));
    bytes.Store<float2>(id.x * 64 + 16, real.zw);
    bytes.Store<double>(id.x * 64 + 24, double(real.x) * 3);
    bytes.Store<uint16_t>(id.x * 64 + 34, uint16_t(input[id.x]));
    let back = bytes.Load<float2>(id.x * 64 + 16);
    output[at++] = asuint(back.x - back.y);
    let part = fixed.Load<Large>(id.x * 8);
    output[at++] = part.b ^ part.c[2].y;
    output[at++] = asuint(part.m[2].z);
    let four = fixed.Load4(whole.z & 60);
    output[at++] = four.x + four.y + four.z + four.w;
    uint before;
    bytes.InterlockedAdd(id.x * 64 + 40, 7, before);
    bytes.InterlockedExchange(id.x * 64 + 44, before + 5, before);
    output[at++] = before;
}
