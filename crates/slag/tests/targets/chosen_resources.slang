// Resources that the program chooses while it runs.

struct Material
{
    Texture2D<float4> color;
    SamplerState smooth;
    float rough;
}

struct Item
{
    float4 weights[2];
    int count;
}

Texture2D<float4> grass, stone;
Texture2D<float4> layers[4];
SamplerState near, far;
Sampler2D<float4> sky;
Sampler2D<float4> ground;
ConstantBuffer<Item> day, night;
RWStructuredBuffer<Item> first, second;
RWStructuredBuffer<float4> colors;
uniform int kind;
uniform uint layer;

// One condition chooses a texture and its sampler, so there are two pairs and not four.
Material choose()
{
    Material m;
    if (kind > 2)
    {
        m.color = grass;
        m.smooth = near;
        m.rough = 0.5;
    }
    else
    {
        m.color = stone;
        m.smooth = far;
        m.rough = 1;
    }
    return m;
}

// Three ways, of which two lead to the same array and differ only in the index.
Texture2D<float4> pick(uint n)
{
    switch (n)
    {
    case 0: return grass;
    case 1: return layers[layer];
    default: return layers[2];
    }
}

[shader("compute")]
[numthreads(4, 4, 1)]
void main(uint3 id: SV_DispatchThreadID)
{
    Material m = choose();
    float4 sum = m.color.SampleLevel(m.smooth, float2(id.xy) * 0.25, 0) * m.rough;

    sum += pick(id.x).Load(int3(id.xy, 0));

    // The textures change places in each round.
    Texture2D<float4> now = grass, next = stone;
    for (int i = 0; i < kind; i++)
    {
        sum += now.Load(int3(i, 0, 0));
        Texture2D<float4> last = now;
        now = next;
        next = last;
    }

    sum += (kind == 1 ? day : night).weights[layer & 1];

    sum += (layer > 7 ? sky : ground).SampleLevel(float2(0.5), 0);

    // The address of an element goes along with the choice.
    RWStructuredBuffer<Item> items = kind > 3 ? first : second;
    items[id.x].weights[id.y & 1] += sum;
    items[id.x].count = kind;

    colors[id.x] = sum;
}
