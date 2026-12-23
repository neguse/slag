// Arrays of constant buffers, of which an element is read as a whole and by its parts.

struct Lamp
{
    float3 color;
    float power;
    float reach[2];
}

struct Tint { float amount; }

ConstantBuffer<Lamp> lamps[3];
ConstantBuffer<Tint> tints[2];
ConstantBuffer<float4> plain[2];
RWStructuredBuffer<float4> result;

float3 shine(Lamp lamp, float distance)
{
    float t = distance < lamp.reach[0] ? 1 : lamp.reach[1];
    return lamp.color * (lamp.power * t);
}

[shader("compute")]
[numthreads(4, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    Lamp first = lamps[id.y];
    let second = lamps[id.z];
    result[id.x] = float4(shine(first, 1) + shine(second, 2), lamps[0].power);
    result[id.x] *= plain[id.y] * tints[id.y].amount;
}
