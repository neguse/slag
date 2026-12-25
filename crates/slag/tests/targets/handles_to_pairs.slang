// targets: spirv metal glsl hlsl dxil
// Where a texture has no sampler of its own, its handle names two things.

struct Object
{
    Sampler2D.Handle picture;
    Texture2D<float4>.Handle plain;
}

StructuredBuffer<Object> objects;
RWStructuredBuffer<float4> colors;

float4 pick(Sampler2D picture) { return picture.SampleLevel(float2(0.5), 0); }

[shader("compute")]
[numthreads(4, 1, 1)]
void gather(uint3 id : SV_DispatchThreadID)
{
    Object o = objects[id.x];
    colors[id.x] = pick(o.picture) + o.plain.Load(int3(0));
}
