// targets: metal spirv
// Metal and SPIR-V have one type for samplers that compare and for those that do not, so a texture can be read both ways with its own sampler.

Sampler2DShadow shadow;
Sampler2D<float> heights;
SamplerCubeShadow around;
Sampler2DShadow several[2];
uniform int which;
RWStructuredBuffer<float4> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    float2 at = float2(id.xy) / 64;
    result[0] = shadow.SampleLevel(at, 0);
    result[1] = shadow.SampleCmpLevelZero(at, 0.5);
    result[2] = shadow.Gather(at);
    result[3] = heights.SampleLevel(at, 0);
    result[4] = heights.SampleCmpLevelZero(at, 0.5);
    result[5] = around.SampleLevel(float3(1, at), 0);
    result[6] = several[which].SampleLevel(at, 0);
}
