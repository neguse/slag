#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Light
{
    float3 color;
    float power;
    matrix<float,int(2),int(3)> turn;
    bool on;
};

struct Light_natural
{
    packed_float3 color;
    float power;
    array<packed_float3, int(2)> turn;
    uchar on;
};

struct Light_constant
{
    float3 color;
    float power;
    array<float3, int(2)> turn;
    uchar on;
};

Light brighter(Light light_0, float by_0)
{
    return Light{ light_0.color, light_0.power * by_0, light_0.turn, light_0.on };
}

float3 lit(const Light_natural device* scene_lights_0, Light_constant constant* scene_sun_0, uint scene_count_0, float3 at_0)
{
    float3 sum_0;
    if(bool(scene_sun_0->on))
    {
        sum_0 = scene_sun_0->color;
    }
    else
    {
        sum_0 = float3(0.0f);
    }
    float3 sum_1 = sum_0;
    uint i_0 = 0U;
    for(;;)
    {
        if(!(i_0 < scene_count_0))
        {
            break;
        }
        sum_1 = sum_1 + float3(scene_lights_0[i_0].color) * float3((at_0 * matrix<float,int(2),int(3)>(float3(scene_lights_0[i_0].turn[0U]), float3(scene_lights_0[i_0].turn[1U]))).x);
        i_0 = i_0 + 1U;
    }
    return sum_1;
}

void keep(Light_natural device* lights_0, uint i_1, Light light_1)
{
    lights_0[i_1].color = light_1.color;
    lights_0[i_1].power = light_1.power;
    lights_0[i_1].turn[0U] = light_1.turn[0U];
    lights_0[i_1].turn[1U] = light_1.turn[1U];
    lights_0[i_1].on = uchar(light_1.on);
}

uint word(const uint device* bytes_0, uint at_1)
{
    return *(const uint device*)((const uchar device*)bytes_0 + int(at_1));
}
