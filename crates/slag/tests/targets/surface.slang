// A lit surface: matrices, a texture, a constant buffer with nested values, and a function for two stages.

struct Light
{
    float3 direction;
    float strength;
    float3 color;
}

cbuffer Frame
{
    float4x4 view_projection;
    Light lights[2];
    int light_count;
}

Texture2D albedo;
SamplerState linear_sampler;

struct Varyings
{
    float4 position : SV_Position;
    float3 normal : NORMAL;
    float2 uv : TEXCOORD0;
    nointerpolation uint material : MATERIAL;
}

float3 shade(Light light, float3 normal)
{
    float amount = max(dot(normal, -light.direction), 0) * light.strength;
    return light.color * amount;
}

[shader("vertex")]
Varyings vertex_main(float3 position : POSITION, float3 normal : NORMAL, float2 uv : TEXCOORD0, uint id : SV_InstanceID)
{
    Varyings o;
    o.position = mul(view_projection, float4(position, 1));
    o.normal = normal;
    o.uv = uv;
    o.material = id % 4;
    return o;
}

[shader("fragment")]
float4 fragment_main(Varyings i, bool is_front : SV_IsFrontFace) : SV_Target
{
    float3 normal = normalize(is_front ? i.normal : -i.normal);
    float4 base = albedo.Sample(linear_sampler, i.uv);
    if (base.a < 0.5)
        discard;
    float3 sum = 0.05;
    for (int n = 0; n < light_count; n++)
        sum += shade(lights[n], normal);
    return float4(base.rgb * sum, i.material == 0 ? 1 : 0.5);
}
