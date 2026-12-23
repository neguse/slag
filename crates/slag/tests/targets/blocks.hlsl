struct Clock_0
{
    float time_0;
    float speed_0;
};

struct SLANG_ParameterGroup_Frame_0
{
    float4 view_0[4L];
    Clock_0 clock_0;
};

cbuffer Frame_0 : register(b0)
{
    SLANG_ParameterGroup_Frame_0 Frame_0;
}

struct SLANG_ParameterGroup_Light_0
{
    float3 direction_0;
    float power_0;
};

cbuffer light_0 : register(b3)
{
    SLANG_ParameterGroup_Light_0 light_0;
}

struct SLANG_ParameterGroup_Table_0
{
    float4 rows_0[4L];
    int count_0;
};

tbuffer Table_0 : register(t0)
{
    SLANG_ParameterGroup_Table_0 Table_0;
}

struct Entry_0
{
    float3 color_0;
    float weight_0;
};

tbuffer entry_0 : register(t1)
{
    Entry_0 entry_0;
}

RWStructuredBuffer<float4> result_0 : register(u0);

struct SLANG_ParameterGroup_Shadow_0
{
    float bias_0;
};

cbuffer Shadow_0 : register(b1)
{
    SLANG_ParameterGroup_Shadow_0 Shadow_0;
}

Texture2D<float> Shadow_depths_0 : register(t2);

struct Clock_1
{
    float time_1;
    float speed_1;
};

struct SLANG_ParameterGroup_Frame_1
{
    float4x4 view_1;
    Clock_1 clock_1;
};

struct SLANG_ParameterGroup_Light_1
{
    float3 direction_1;
    float power_1;
};

float now_0(SLANG_ParameterGroup_Frame_1 this_0)
{
    return this_0.clock_1.time_1 * this_0.clock_1.speed_1;
}

float3 towards_0(SLANG_ParameterGroup_Light_1 this_1, float amount_0)
{
    return this_1.direction_1 * (this_1.power_1 * amount_0);
}

float get_0(uint2 location_0)
{
    return Shadow_depths_0.Load(int3(location_0, int(0)));
}

[shader("compute")]
[numthreads(4, 1, 1)]
void main(uint3 id_0 : SV_DispatchThreadID)
{
    SLANG_ParameterGroup_Frame_1 _S1 = { float4x4(Frame_0.view_0[0U], Frame_0.view_0[1U], Frame_0.view_0[2U], Frame_0.view_0[3U]), { Frame_0.clock_0.time_0, Frame_0.clock_0.speed_0 } };
    SLANG_ParameterGroup_Light_1 _S2 = { light_0.direction_0, light_0.power_0 };
    result_0[id_0.x] = float4((mul(float4x4(Frame_0.view_0[0U], Frame_0.view_0[1U], Frame_0.view_0[2U], Frame_0.view_0[3U]), Table_0.rows_0[id_0.x % 4U]) * now_0(_S1)).xyz + (towards_0(_S2, 2.0f) + entry_0.color_0 * entry_0.weight_0), Shadow_0.bias_0 + get_0(id_0.xy) + float(Table_0.count_0));
}
