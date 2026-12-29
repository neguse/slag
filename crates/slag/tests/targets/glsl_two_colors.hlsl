struct main_Result_0
{
    float4 color_0 : SV_Target;
    float4 factor_0 : SV_Target1;
};

main_Result_0 main(float4 tint_0 : COLOR)
{
    main_Result_0 _S1 = { tint_0, (float4)tint_0.w };
    return _S1;
}
