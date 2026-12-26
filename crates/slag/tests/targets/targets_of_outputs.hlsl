struct Painted_0
{
    float4 first_0 : SV_Target1;
    float4 chosen_0 : SV_Target;
    float4 last_0[2L] : SV_Target3;
    float4 other_0 : SV_Target2;
};

Painted_0 fragment(float2 at_0 : AT)
{
    Painted_0 _S1 = { at_0.xyxy, at_0.yxyx, { at_0.xxyy, at_0.yyxx }, at_0.yxxy };
    return _S1;
}
