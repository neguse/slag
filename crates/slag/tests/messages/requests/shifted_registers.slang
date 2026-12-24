Texture2D<float4> image : register(t0);
[[vk::binding(3)]] RWStructuredBuffer<float4> output;

[shader("compute")] [numthreads(1, 1, 1)]
void fill() { output[0] = image.Load(int3(0)); }
