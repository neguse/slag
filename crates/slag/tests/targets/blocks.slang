// The members of a block stand for themselves, unless the block names a variable.

cbuffer Frame
{
    // Only what every value has takes room in the buffer.
    static const int ROWS = 4;
    float4x4 view;
    struct Clock
    {
        float time;
        float speed;
    }
    Clock clock;
    float now() { return clock.time * clock.speed; }
}

cbuffer Light : register(b3)
{
    float3 direction;
    float power;
    float3 towards(float amount) { return direction * (power * amount); }
} light;

// A texture buffer takes the numbers of textures where these are counted apart.
tbuffer Table
{
    float4 rows[4];
    int count;
}

struct Entry
{
    float3 color;
    float weight;
}

TextureBuffer<Entry> entry;

namespace shadow
{
    cbuffer Shadow
    {
        float bias;
        Texture2D<float> depths;
    }
}

RWStructuredBuffer<float4> result;

[shader("compute")]
[numthreads(4, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    float4 v = mul(view, rows[id.x % ROWS]) * now();
    v.xyz += light.towards(2) + entry.color * entry.weight;
    v.w = shadow::bias + shadow.depths[id.xy] + count;
    result[id.x] = v;
}
