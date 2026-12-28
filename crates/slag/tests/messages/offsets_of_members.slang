struct Overlapping
{
    float2 a;
    [[vk::offset(4)]] float b;
}

struct Crooked
{
    float a;
    [[vk::offset(20)]] float3 b;
}

ConstantBuffer<Overlapping> overlapping;
ConstantBuffer<Crooked> crooked;

[shader("fragment")]
float4 paint() : SV_Target
{
    return overlapping.a.xyxy * overlapping.b + crooked.b.xyzz * crooked.a;
}
