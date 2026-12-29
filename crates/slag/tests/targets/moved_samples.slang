// targets: spirv hlsl dxil
// No target moves the location in a texture that a shader writes, so the program adds the offset itself.

RWTexture2DMS<float4, 4> image;
RWTexture2DMSArray<uint, 4> numbers;
RWStructuredBuffer<float4> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    uint status;
    result[0] = image.Load(int2(id.xy), 1, int2(1, -1));
    result[1] = image.Load(int2(id.xy), id.z, int2(id.yx), status);
    result[2] = CheckAccessFullyMapped(status) ? numbers.Load(int3(id), 2, int3(1, 0, 2)) : 0;
}
