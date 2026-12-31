// targets: hlsl metal wgsl spirv glsl dxil
// An array that a setting has made empty has no declaration, so what uses one of its elements does nothing.

static const int COUNT = 0;

struct Material
{
    float4 color;
    Texture2D<float4> details[COUNT];
};

Texture2D<float4> image;
Texture2D<float4> images[COUNT];
SamplerState samplers[COUNT];
RWStructuredBuffer<float4> outputs[COUNT];
ConstantBuffer<float4> blocks[COUNT];
ConstantBuffer<Material> material;
RWStructuredBuffer<float4> colors;

float4 read(Texture2D<float4> t) { return t.Load(int3(0)); }

struct Set
{
    Texture2D<float4> all[];
    __init(Texture2D<float4> all[]) { this.all = all; }
    float4 at(uint i) { return all[i].Load(int3(1)); }
}
float4 readFrom(Texture2D<float4> all[], uint i) { return Set(all).at(i); }

[shader("compute")]
[numthreads(1, 1, 1)]
void use_elements(uint3 id : SV_DispatchThreadID)
{
    colors[0] = images[id.x].Load(int3(0));
    colors[1] = image.SampleLevel(samplers[id.x], float2(0), 0);
    outputs[id.x][0] = 1;
    colors[2] = blocks[id.x];
    colors[3] = material.details[id.x].Load(int3(0)) + material.color;
    colors[4] = read(images[id.y]);
    // The length is forgotten on the way.
    colors[5] = readFrom(images, id.x);
}
