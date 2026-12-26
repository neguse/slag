// targets: spirv-1.5 glsl-4.60 hlsl-6.3 dxil-6.3
// What a function needs can be all that a shader model stands for, and one name says so for every target.
Texture2D images[];
RWStructuredBuffer<float4> results;

[shader("compute")]
[numthreads(4, 4, 1)]
void run(uint3 i : SV_DispatchThreadID)
{
    results[i.x] = images[NonUniformResourceIndex(i.y)][i.xy];
    results[i.y] = dot4add_u8packed(i.x, i.y, i.z);
}

// Every device with Vulkan has these, so nobody has to ask for them.
Texture2D image;
SamplerState smooth;

[shader("fragment")]
float4 paint(float2 at : AT) : SV_Target
{
    return ddx_fine(at.x) + image.CalculateLevelOfDetail(smooth, at);
}
