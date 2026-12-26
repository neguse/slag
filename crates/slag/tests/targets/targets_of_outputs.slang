// An output whose semantic names no render target takes the next one that is free.

struct Painted
{
    float4 first : COLOR;
    float4 chosen : SV_Target0;
    float4 last[2] : GLOW;
    float4 other : SV_Target2;
};

[shader("fragment")]
Painted fragment(float2 at : AT)
{
    return { at.xyxy, at.yxyx, { at.xxyy, at.yyxx }, at.yxxy };
}
