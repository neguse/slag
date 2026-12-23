struct Input_0
{
    float4 position_0 : SV_Position;
    nointerpolation float3 color_0 : COLOR;
    nointerpolation float2 corner_0 : CORNER;
    float3 normal_0 : NORMAL;
    row_major float2x3 frame_0 : FRAME;
    column_major float3x2 turn_0 : TURN;
    float3 near_0 : SV_Barycentrics;
    noperspective float3 flat_0 : SV_Barycentrics1;
    nointerpolation int lod_0 : LOD;
};

struct Input_1
{
    float4 position_1 : SV_Position;
    nointerpolation float3 color_1 : COLOR;
    nointerpolation float2 corner_1 : CORNER;
    float3 normal_1 : NORMAL;
    row_major float2x3 frame_1 : FRAME;
    column_major float3x2 turn_1 : TURN;
    float3 near_1 : SV_Barycentrics;
    noperspective float3 flat_1 : SV_Barycentrics1;
    nointerpolation int lod_1 : LOD;
};

float4 vertices(Input_0 i_0) : SV_Target
{
    float3 c_0 = (float3)0.0f;
    uint k_0 = 0U;
    for(;;)
    {
        if(!(k_0 < 3U))
        {
            break;
        }
        c_0 = c_0 + GetAttributeAtVertex(i_0.color_0, k_0) * i_0.near_0[k_0];
        k_0 = k_0 + 1U;
    }
    return float4(c_0 + i_0.flat_0, GetAttributeAtVertex(i_0.corner_0, 2U).y);
}

float4 places(Input_1 i_1) : SV_Target
{
    float2x3 m_0 = EvaluateAttributeAtSample(i_1.frame_1, uint(i_1.lod_1));
    float3x2 _S1 = EvaluateAttributeCentroid(i_1.turn_1);
    return float4(normalize(EvaluateAttributeCentroid(i_1.normal_1)) + EvaluateAttributeSnapped(i_1.normal_1, int2(3L, int(-4))) + m_0[1L] + _S1[2L].xyx, EvaluateAttributeCentroid(i_1.normal_1).y);
}
