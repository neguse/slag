struct O_0
{
    float4 a_0 : SV_Target;
    float4 b_0 : SV_Target2;
    float depth_0 : SV_Depth;
};

O_0 several_fs(float2 uv_0 : TEXCOORD)
{
    float4 _S1 = float4(uv_0, 0.0f, 1.0f);
    O_0 _S2 = { _S1, _S1.wzyx, 0.5f };
    return _S2;
}

float4 single_fs(float2 uv_1 : TEXCOORD) : SV_Target1
{
    return float4(uv_1, uv_1);
}
