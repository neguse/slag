// targets: spirv glsl hlsl dxil
// Inputs of a fragment shader at other places than the pixel.

struct Input
{
    float4 position : SV_Position;
    nointerpolation float3 color : COLOR;
    pervertex float2 corner : CORNER;
    float3 normal : NORMAL;
    float2x3 frame : FRAME;
    column_major float3x2 turn : TURN;
    float3 near : SV_Barycentrics;
    noperspective float3 flat : SV_Barycentrics;
    int lod : LOD;
};

float3 at_centroid(float3 v) { return normalize(EvaluateAttributeAtCentroid(v)); }

[shader("fragment")]
float4 vertices(Input i) : SV_Target
{
    float3 c = 0;
    for (uint k = 0; k < 3; k++)
        c += GetAttributeAtVertex(i.color, k) * i.near[k];
    return float4(c + i.flat, GetAttributeAtVertex(i.corner, 2).y);
}

[shader("fragment")]
float4 places(Input i) : SV_Target
{
    float3 n = at_centroid(i.normal) + EvaluateAttributeSnapped(i.normal, int2(3, -4));
    float2x3 m = EvaluateAttributeAtSample(i.frame, uint(i.lod));
    float3x2 t = EvaluateAttributeAtCentroid(i.turn);
    return float4(n + m[1] + t[2].xyx, EvaluateAttributeAtCentroid(i.normal.y));
}
