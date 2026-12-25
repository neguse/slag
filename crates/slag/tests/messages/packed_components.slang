#define OFFSET(c) : packoffset(c)

cbuffer Settings
{
    float2 size : packoffset(c0.xyz);
    float4 tint : packoffset(c1.q);
    float4 light OFFSET(d2);
    float4 fog OFFSET(c3.q);
}
