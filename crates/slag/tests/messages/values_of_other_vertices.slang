[shader("fragment")]
float4 paint(nointerpolation float4 color : COLOR, float2 uv : UV) : SV_Target
{
    float4 twice = color * 2;
    return GetAttributeAtVertex(twice, 1) + GetAttributeAtVertex(uv, 0).xyxy;
}
