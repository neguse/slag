float4 main(uint _layer_0 : SV_RenderTargetArrayIndex, uint _viewport_0 : SV_ViewportArrayIndex) : SV_Target
{
    return float4(float(int(_layer_0)), float(int(_viewport_0)), 0.0f, 1.0f);
}
