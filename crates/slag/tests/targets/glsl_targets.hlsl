struct main_Result_0
{
    float4 glow_0 : SV_Target2;
    float4 color_0 : SV_Target;
    float2 motion_0[2L] : SV_Target4;
};

main_Result_0 main(float2 at_0 : COLOR)
{
    main_Result_0 _S1 = { float4(at_0, 0.0f, 1.0f), float4(1.0f, at_0, 0.5f), { at_0, -at_0 } };
    return _S1;
}
