// targets: hlsl-6.8
// What a shader can receive together, and where it can evaluate it.

[shader("fragment")]
float4 covered(uint some : SV_Coverage, uint all : SV_InnerCoverage) : SV_Target
{
    return some + all;
}

[shader("fragment")]
float4 between(nointerpolation float3 weights : SV_Barycentrics) : SV_Target
{
    return weights.xyzz;
}

[shader("fragment")]
float4 full(float4 many[32] : MANY, uint view : SV_ViewID) : SV_Target
{
    return many[0] * view;
}

[shader("fragment")]
float4 elsewhere(float4 place : SV_Position) : SV_Target
{
    return EvaluateAttributeAtSample(place, 0);
}

[shader("vertex")]
float4 crowded(float4 many[33] : MANY) : SV_Position
{
    return many[32];
}

[shader("fragment")]
float4 ninth(float2 at : AT) : SV_Target8
{
    return at.xyxy;
}
