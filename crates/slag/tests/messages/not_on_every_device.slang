// targets: spirv glsl metal wgsl hlsl dxil
// What a device does not have will not come with another version of slag, so each message says what to write in its place.

Sampler2DShadow shadow;
Texture2D<float2> pair;
SamplerComparisonState compares;
RWStructuredBuffer<float4> result;
StructuredBuffer<int> numbers;

[shader("compute")]
[numthreads(4, 4, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    result[0] = shadow.SampleLevel(float2(0.5), 0) + shadow.SampleCmpLevelZero(float2(0.5), 0.25);
    result[1] = pair.GatherCmpGreen(compares, float2(0.5), 0.5);
    result[2] = QuadReadLaneAt(id.x, numbers[0]);
}
