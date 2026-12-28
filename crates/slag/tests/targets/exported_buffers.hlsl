struct Light_natural
{
    float3 color;
    float power;
    float3 turn[2L];
    uint on;
};

struct Light_constant
{
    float3 color;
    float power;
    float3 turn[2L];
    uint on;
};

struct Light_0
{
    float3 color_0;
    float power_0;
    float2x3 turn_0;
    bool on_0;
};

struct Light
{
    float3 color;
    float power;
    row_major float2x3 turn;
    bool on;
};

export
float3 lit_0(StructuredBuffer<Light_natural> scene_lights_0, ConstantBuffer<Light_constant> scene_sun_0, uint scene_count_0, float3 at_0)
{
    float3 sum_0;
    if(bool(scene_sun_0.on))
    {
        sum_0 = scene_sun_0.color;
    }
    else
    {
        sum_0 = (float3)0.0f;
    }
    float3 sum_1 = sum_0;
    uint i_0 = 0U;
    for(;;)
    {
        if(!(i_0 < scene_count_0))
        {
            break;
        }
        sum_1 = sum_1 + scene_lights_0[i_0].color * mul(float2x3(scene_lights_0[i_0].turn[0U], scene_lights_0[i_0].turn[1U]), at_0).x;
        i_0 = i_0 + 1U;
    }
    return sum_1;
}

export
uint word(ByteAddressBuffer bytes_0, uint at_1)
{
    return bytes_0.Load(int(at_1));
}

Light_0 brighter_0(Light_0 light_0, float by_0)
{
    Light_0 _S1 = { light_0.color_0, light_0.power_0 * by_0, light_0.turn_0, light_0.on_0 };
    return _S1;
}

export
Light brighter(Light light_1, float by_1)
{
    Light_0 _S2 = { light_1.color, light_1.power, light_1.turn, light_1.on };
    Light_0 _S3 = brighter_0(_S2, by_1);
    Light _S4;
    _S4.color = _S3.color_0;
    _S4.power = _S3.power_0;
    _S4.turn = _S3.turn_0;
    _S4.on = _S3.on_0;
    return _S4;
}

export
void keep(RWStructuredBuffer<Light_natural> lights_0, uint i_1, Light light_2)
{
    lights_0[i_1].color = light_2.color;
    lights_0[i_1].power = light_2.power;
    lights_0[i_1].turn[0U] = light_2.turn[0U];
    lights_0[i_1].turn[1U] = light_2.turn[1U];
    lights_0[i_1].on = uint(light_2.on);
}
