#version 450
#extension GL_EXT_samplerless_texture_functions : require

struct Sample_0
{
    vec3 place_0;
    uint is_hit_0;
};

layout(std430, binding = 0) buffer StructuredBuffer_Sample_t_0
{
    Sample_0 _data[];
} samples_0;

layout(binding = 1)
uniform texture2D image_0;

struct Sample_1
{
    vec3 place_1;
    bool is_hit_1;
};

float weight_0(vec3 n_0)
{
    return max(n_0.y, 0.10000000149011612);
}

float shade(Sample_1 s_0, inout float light_0)
{
    light_0 = light_0 + weight_0(s_0.place_1);
    float _S1;
    if(s_0.is_hit_1)
    {
        _S1 = light_0;
    }
    else
    {
        _S1 = 0.0;
    }
    return _S1;
}

void keep(uint i_0, Sample_1 s_1, out Sample_1 old_0)
{
    old_0 = Sample_1(samples_0._data[i_0].place_0, bool(samples_0._data[i_0].is_hit_0));
    samples_0._data[i_0].place_0 = s_1.place_1;
    samples_0._data[i_0].is_hit_0 = uint(s_1.is_hit_1);
}

vec4 texel(uvec2 at_0)
{
    return texelFetch(image_0, ivec2(at_0), 0);
}
