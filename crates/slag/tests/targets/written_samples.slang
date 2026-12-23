// targets: spirv glsl hlsl dxil
// Textures with several samples that a shader writes. Metal and WebGPU have none.

RWTexture2DMS<float4> image;
[format("r32ui")] RWTexture2DMSArray<uint> numbers;
RWTexture2DMS<float2, 4> pairs;

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    image[id.xy, id.z] = image.Load(int2(id.xy), 1) + 1;
    numbers[id, 2] = numbers[id, 1] + 3;
    pairs[id.xy, 3] = float2(1, 2);
}
