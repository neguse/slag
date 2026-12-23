// targets: spirv glsl
// Arrays whose length the host sets, in every place where these languages have them.

[SpecializationConstant] const int COUNT = 4;
[vk::constant_id(3)] const uint FEW = 3;

struct Item { float3 at; float size; };
struct Items { int number; Item all[COUNT]; };
struct Weights { bool wide; float2 all[COUNT + 1]; };
struct Images { Texture2D<float4> all[FEW]; SamplerState smooth; };
struct Track { int number; float at[COUNT * 2]; };

ConstantBuffer<Items> items;
ParameterBlock<Weights> weights;
cbuffer Loose { int first; float list[COUNT * 2]; }
Images images;
RWStructuredBuffer<float> many[COUNT + 1];
RWStructuredBuffer<float> written;

static float owned[COUNT];
static Track start = {};
groupshared float together[COUNT * 3 % 7];

void fill(out float a[COUNT], float first)
{
    for (int i = 0; i < COUNT; i++)
        a[i] = first + i;
}
Track make(int number)
{
    Track t = {};
    t.number = number;
    t.at[1] = number;
    return t;
}

[shader("compute")]
[numthreads(4, 1, 1)]
void main(uint3 id : SV_DispatchThreadID, uint nr : SV_GroupIndex)
{
    together[nr] = nr;
    GroupMemoryBarrierWithGroupSync();

    float a[COUNT];
    fill(a, 1);
    owned = a;
    Track t = nr == 0 ? make(2) : start;

    // Whole arrays go from one variable to the other, and out of buffers.
    Item copied[COUNT] = items.all;
    float2 rows[COUNT + 1] = weights.all;

    // GLSL knows only the length that is written here, so numbers beyond it need care.
    written[0] = a[0] + a[3] + a[5] + owned[nr] + t.at[1] + t.at[nr];
    written[1] = copied[nr].size + rows[nr].y + items.all[nr].at.z + list[nr] + weights.all[nr].x;
    written[2] = images.all[nr].SampleLevel(images.smooth, float2(0), 0).x;
    many[nr][0] = together[nr] + float(weights.wide);
}
