// Arrays of resources that a setting has made empty. Nothing is declared for them, and nothing is left of what uses them.

static const int COUNT = 0;

struct Material
{
    float4 color;
    Texture2D<float4> details[COUNT];
    Texture2D<float4> base[1];
};

Texture2D<float4> first;
Texture2D<float4> none[COUNT];
Texture2D<float4> second;
SamplerState samplers[COUNT];
ConstantBuffer<float4> blocks[COUNT];
RWStructuredBuffer<float4> outputs[COUNT];
ConstantBuffer<Material> material;
RWStructuredBuffer<float4> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void run(uint3 id : SV_DispatchThreadID)
{
    float4 sum = first.Load(int3(0)) + second.Load(int3(0));
    for (int i = 0; i < COUNT; i++)
    {
        sum += none[i].Load(int3(0)) + first.SampleLevel(samplers[i], float2(0), 0);
        sum += blocks[i] + material.details[i].Load(int3(0));
        outputs[i][0] = sum;
    }
    result[0] = sum + material.color + material.base[0].Load(int3(0));
}
