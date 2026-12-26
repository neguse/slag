struct Painted_0
{
    bool2 flags_0 : SV_Target;
    float2 rows_0_0 : SV_Target1;
    float2 rows_1_0 : SV_Target2;
    uint count_0 : SV_Target3;
};

Painted_0 paint(float4 at_0 : AT)
{
    Painted_0 _S1 = { at_0.xy > 0.0f, at_0.xy, at_0.zw, uint(at_0.x) };
    return _S1;
}
