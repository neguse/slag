// targets: metal
[shader("fragment")]
[postdepthcoverage]
float4 paint(uint covered : SV_Coverage) : SV_Target
{
    return covered;
}
