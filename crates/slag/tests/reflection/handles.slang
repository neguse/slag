// Handles of resources between stages, where they have names of their own, and in buffers, where they are numbers.
struct Paint
{
    Texture2D<float4>.Handle picture;
    float2 uv;
}

struct Passed
{
    float4 position : SV_Position;
    Paint paint;
    SamplerState.Handle sampler;
    StructuredBuffer<float>.Handle lists[2];
    float last;
}

struct Settings
{
    Paint paint;
    Texture2D<float4>.Handle others[3];
}

ConstantBuffer<Settings> settings;
StructuredBuffer<Texture2D<float4>.Handle> pictures;
uniform Texture2D<float4>.Handle* first;

[shader("vertex")]
Passed fill(
    float4 position : POSITION,
    Texture2D<float4>.Handle picture : TEXCOORD0,
    SamplerState.Handle sampler : TEXCOORD1,
    StructuredBuffer<float>.Handle list : TEXCOORD2)
{
    Passed p;
    p.position = position;
    p.paint = Paint(picture, position.xy);
    p.sampler = sampler;
    p.lists[0] = list;
    p.lists[1] = list;
    p.last = settings.paint.uv.x;
    return p;
}

[shader("fragment")]
float4 shade(Passed p) : SV_Target
{
    return p.paint.picture.Sample(p.sampler, p.paint.uv) + pictures[0].Load(int3(0)) * p.last;
}
