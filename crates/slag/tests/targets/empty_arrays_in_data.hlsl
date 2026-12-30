struct Light_0
{
    float far_0;
};

struct Settings_0
{
    float4 many_0[8L];
    Light_0 lights_0[2L];
};

cbuffer settings_0 : register(b0)
{
    Settings_0 settings_0;
}

struct Corner_0
{
    float4 place_0 : SV_Position;
    float lights_0_far_0 : _SLANG_ATTR;
    float lights_1_far_0 : _SLANG_ATTR1;
    float share_0 : _SLANG_ATTR2;
};

struct Corner_1
{
    float4 place_1 : SV_Position;
    float lights_0_far_1 : _SLANG_ATTR;
    float lights_1_far_1 : _SLANG_ATTR1;
    float share_1 : _SLANG_ATTR2;
};

Corner_0 corner(uint id_0 : SV_VertexID)
{
    float _S1 = settings_0.many_0[id_0].x;
    float _S2;
    if(id_0 < 0U)
    {
        _S2 = 0.0f + 0.0f;
    }
    else
    {
        _S2 = 0.0f;
    }
    Corner_0 _S3 = { settings_0.many_0[id_0], 0.0f, 0.0f, _S1 + _S2 };
    return _S3;
}

float4 colour(Corner_1 c_0) : SV_Target
{
    return (float4)(c_0.share_1 + c_0.lights_1_far_1);
}
