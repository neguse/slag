// A render target has no truth values, and each row of a matrix goes to a target of its own.

struct Painted
{
    bool2 flags : SV_Target0;
    float2x2 rows : SV_Target1;
    uint count : SV_Target3;
};

[shader("fragment")]
Painted paint(float4 at : AT)
{
    return { at.xy > 0, float2x2(at), uint(at.x) };
}
