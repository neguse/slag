// targets: spirv metal glsl hlsl-6.6 dxil-6.6
// A thread that only helps its neighbours still runs after `discard`, and can ask whether it is one.

RWStructuredBuffer<uint> seen;

[shader("pixel")]
float4 shade(float4 at : SV_Position, float cut : CUT) : SV_Target
{
    if (cut < 0.5)
        discard;
    let slope = ddx(cut);
    if (IsHelperLane())
        return float4(0);
    seen[uint(at.x)] = 1;
    return float4(slope);
}
