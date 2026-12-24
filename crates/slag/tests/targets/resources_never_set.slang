// Resources that nothing sets, or only on some ways. What uses them goes away, and the rest stays.

struct Item
{
    float4 color;
    uint count;
}

struct Material
{
    Texture2D<float4> color;
    Texture2D<float4> normal;
    float rough;
}

Texture2D<float4> grass;
SamplerState near;
ConstantBuffer<Item> day;
RWStructuredBuffer<Item> items;
RWStructuredBuffer<float4> colors;
uniform int kind;

// Only one of the textures is there, and this says which.
Material plain(Texture2D<float4> color)
{
    Material m;
    m.color = color;
    m.rough = 0.5;
    return m;
}

[noinline]
float4 shade(Material m, float2 uv)
{
    float4 sum = m.color.SampleLevel(near, uv, 0) * m.rough;
    if (kind == 7)
        sum += m.normal.SampleLevel(near, uv, 0);
    return sum;
}

[shader("compute")]
[numthreads(4, 4, 1)]
void main(uint3 id: SV_DispatchThreadID)
{
    float4 sum = shade(plain(grass), float2(id.xy) * 0.25);

    Texture2D<float4> image;
    SamplerState smooth;
    Sampler2D<float4> sky;
    if (kind == 1)
        sum += image.Load(int3(id.xy, 0));
    if (kind == 2)
        sum += grass.SampleLevel(smooth, float2(0.5), 0);
    if (kind == 3)
        sum += sky.SampleLevel(float2(0.5), 0);

    RWTexture2D<float4> target;
    target[id.xy] = sum;

    // Through the address of an element, and out of a buffer with constants.
    RWStructuredBuffer<Item> list;
    list[id.x].color += sum;
    list[id.x].count++;
    ConstantBuffer<Item> night;
    if (kind > 3)
        night = day;
    sum += night.color;
    ConstantBuffer<Item> dusk;
    if (kind == 4)
        sum += dusk.color;

    // One of the two elements is never set.
    Texture2D<float4> pages[2];
    pages[0] = grass;
    sum += pages[kind & 1].Load(int3(id.xy, 1));

    items[id.x].count = 1;
    colors[id.x] = sum;
}
