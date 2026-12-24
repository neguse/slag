RWStructuredBuffer<uint> seen_0 : register(u0);

float4 shade(float4 at_0 : SV_Position, float cut_0 : CUT) : SV_Target
{
    if(cut_0 < 0.5f)
    {
        discard;
    }
    float slope_0 = ddx(cut_0);
    float4 _S1;
    if(IsHelperLane())
    {
        _S1 = (float4)0.0f;
    }
    else
    {
        seen_0[uint(at_0.x)] = 1U;
        _S1 = (float4)slope_0;
    }
    return _S1;
}
