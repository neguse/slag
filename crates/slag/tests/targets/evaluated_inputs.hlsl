struct Passed_0
{
    float4 place_0 : SV_Position;
    float4 colors_0[2L] : COLOR;
    nointerpolation float2 flat_0 : FLAT;
    nointerpolation uint2 numbers_0 : NUMBERS;
    row_major float2x3 turn_0 : TURN;
};

float4 fragment(Passed_0 v_0, uint i_0 : SV_SampleIndex) : SV_Target
{
    float4 sum_0 = EvaluateAttributeAtSample(v_0.colors_0[1L], i_0) + EvaluateAttributeSnapped(v_0.colors_0[i_0 & 1U], int2(1L, int(-2)));
    float2 _S1 = sum_0.zw + float2(v_0.numbers_0);
    float2x3 _S2 = EvaluateAttributeCentroid(v_0.turn_0);
    return float4(float4(sum_0.xy + v_0.flat_0, _S1).xyz + _S2[1L], _S1.y);
}

float4 small(half4 color_0 : COLOR, row_major half2x2 turn_1 : TURN, nointerpolation int2 step_0 : STEP) : SV_Target
{
    half4 sum_1 = EvaluateAttributeSnapped(color_0, int2(1L, int(-2))) + EvaluateAttributeSnapped(color_0, step_0);
    half2x2 _S3 = EvaluateAttributeAtSample(turn_1, 0U);
    half4 sum_2 = sum_1;
    sum_2.xy = sum_1.xy + _S3[1L];
    return float4(sum_2);
}
