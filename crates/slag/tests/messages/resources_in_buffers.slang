// targets: spirv hlsl
// Vulkan needs a binding for each resource, also when the program declares it inside of a buffer.
struct Surface { float4 color; Texture2D<float4> map; SamplerState sampler; }
struct Only { Texture2D<float4> map; }

struct Layer { float weight; Texture2D<float4> mask; }
struct Stack { ConstantBuffer<Layer> layer; }

ConstantBuffer<Surface> surface;
ConstantBuffer<Surface> again;
ConstantBuffer<Only> only;
ParameterBlock<Surface> block;
ParameterBlock<Stack> stack;
cbuffer Settings { float strength; Texture2D<float4> noise; }
RWStructuredBuffer<float4> output;

[shader("compute")] [numthreads(1, 1, 1)]
void pixel(uint3 id : SV_DispatchThreadID)
{
    output[0] = surface.map.Load(int3(0)) * strength + again.color + block.color + only.map.Load(int3(0));
    output[1] = stack.layer.mask.Load(int3(0)) * stack.layer.weight;
}
