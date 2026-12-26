// targets: spirv glsl hlsl-6.2 dxil-6.2
// An input that is the same everywhere in a triangle is itself wherever it is evaluated.

struct Passed
{
    float4 place : SV_Position;
    float4 colors[2] : COLOR;
    nointerpolation float2 flat : FLAT;
    uint2 numbers : NUMBERS;
    float2x3 turn : TURN;
};

[shader("fragment")]
float4 fragment(Passed v, uint i : SV_SampleIndex) : SV_Target
{
    float4 sum = EvaluateAttributeAtSample(v.colors[1], i);
    sum += EvaluateAttributeSnapped(v.colors[i & 1], int2(1, -2));
    sum.xy += EvaluateAttributeAtCentroid(v.flat);
    sum.zw += EvaluateAttributeAtSample(v.numbers, 1);
    sum.xyz += EvaluateAttributeAtCentroid(v.turn[1]);
    return sum;
}

// Functions for small numbers take a small offset too.
[shader("fragment")]
float4 small(half4 color : COLOR, half2x2 turn : TURN, nointerpolation int2 step : STEP) : SV_Target
{
    half4 sum = EvaluateAttributeSnapped(color, int2(1, -2)) + EvaluateAttributeSnapped(color, step);
    sum.xy += EvaluateAttributeAtSample(turn[1], 0);
    return sum;
}
