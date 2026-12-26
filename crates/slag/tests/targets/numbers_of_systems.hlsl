struct Passed_0
{
    float4 place_0 : SV_Position;
    float4 color_0 : COLOR1;
};

struct Passed_1
{
    float4 place_1 : SV_Position;
    float4 color_1 : COLOR1;
};

Passed_0 vertex(uint i_0 : SV_VertexID, uint k_0 : SV_InstanceID)
{
    float _S1 = float(k_0);
    Passed_0 _S2 = { float4(float(i_0), _S1, 0.0f, 1.0f), (float4)_S1 };
    return _S2;
}

float4 fragment(Passed_1 v_0, bool front_0 : SV_IsFrontFace) : SV_Target
{
    return select(front_0, v_0.color_1, v_0.place_1);
}
