[[vk::binding(0, 0)]] RWStructuredBuffer<float4> output;
[[vk::binding(1, 0)]] ConstantBuffer<DescriptorHandle<Texture2D<float4>>> chosen;

[shader("compute")] [numthreads(1, 1, 1)]
void fill() { output[0] = chosen.Load(int3(0)); }
