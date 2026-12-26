// targets: spirv metal wgsl glsl hlsl-6.0 dxil-6.0
// The whole content of a block can be a resource, also another block, and the content of that needs no struct either.
struct Tints { ConstantBuffer<float> main; ConstantBuffer<float2x2> turn; float bias; }

ParameterBlock<RWStructuredBuffer<int>> list;
ParameterBlock<Texture2D<float>> picture;
ParameterBlock<ConstantBuffer<int>> scale;
ParameterBlock<Tints> tints;

[shader("compute")]
[numthreads(4, 1, 1)]
void computeMain(uint3 id: SV_DispatchThreadID)
{
    float tint = tints.main + tints.turn[1].x + tints.bias;
    list[id.x] = int(picture[id.xy] + tint) * scale;
}
