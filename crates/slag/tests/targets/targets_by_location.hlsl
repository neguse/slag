struct paint_Result_0
{
    float4 color_0 : SV_Target3;
    float4 glow_0 : SV_Target4;
    float4 free_0 : SV_Target;
    float4 near_0 : SV_Target1;
};

struct Named_0
{
    float4 one_0 : SV_Target;
    float4 two_0 : SV_Target2;
};

paint_Result_0 paint(float2 at_0 : AT)
{
    paint_Result_0 _S1 = { at_0.xyxy, at_0.yxyx, at_0.xxyy, at_0.yyxx };
    return _S1;
}

Named_0 name(float2 at_1 : AT)
{
    Named_0 _S2 = { at_1.xyxy, at_1.yxyx };
    return _S2;
}
