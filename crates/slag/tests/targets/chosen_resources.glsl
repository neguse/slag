#version 450
#extension GL_EXT_samplerless_texture_functions : require
#extension GL_EXT_nonuniform_qualifier : require

layout(binding = 1) uniform texture2D grass_0;

layout(binding = 2) uniform texture2D stone_0;

layout(binding = 3) uniform texture2D layers_0[4];

layout(binding = 4) uniform sampler near_0;

layout(binding = 5) uniform sampler far_0;

layout(binding = 6) uniform sampler2D sky_0;

layout(binding = 7) uniform sampler2D ground_0;

struct Item_0
{
    vec4 weights_0[2];
    int count_0;
};

layout(std140, binding = 8) uniform block_Item_0
{
    vec4 weights_0[2];
    int count_0;
} day_0;

layout(std140, binding = 9) uniform block_Item_1
{
    vec4 weights_0[2];
    int count_0;
} night_0;

struct Item_1
{
    vec4 weights_1[2];
    int count_1;
};

layout(std430, binding = 10) buffer StructuredBuffer_Item_0
{
    Item_1 _data[];
} first_0;

layout(std430, binding = 11) buffer StructuredBuffer_Item_1
{
    Item_1 _data[];
} second_0;

layout(std430, binding = 12) buffer StructuredBuffer_vec4_0
{
    vec4 _data[];
} colors_0;

struct GlobalParams_0
{
    int kind_0;
    uint layer_0;
};

layout(std140, binding = 0) uniform block_GlobalParams_0
{
    int kind_0;
    uint layer_0;
} globalParams_0;

vec4 Load_0(ivec3 location_0)
{
    return texelFetch(stone_0, location_0.xy, location_0.z);
}

vec4 Load_1(ivec3 location_1)
{
    return texelFetch(grass_0, location_1.xy, location_1.z);
}

vec4 Load_2(uint this_0, ivec3 location_2)
{
    return texelFetch(layers_0[nonuniformEXT(this_0)], location_2.xy, location_2.z);
}

layout(local_size_x = 4, local_size_y = 4, local_size_z = 1) in;
void main()
{
    bool _S1 = globalParams_0.kind_0 > 2;
    float m_0 = _S1 ? 0.5 : 1.0;
    vec2 _S2 = vec2(gl_GlobalInvocationID.xy) * 0.25;
    vec4 _S3;
    if(_S1)
    {
        _S3 = textureLod(sampler2D(grass_0, near_0), _S2, 0.0);
    }
    else
    {
        _S3 = textureLod(sampler2D(stone_0, far_0), _S2, 0.0);
    }
    vec4 sum_0 = _S3 * m_0;
    bool _S4;
    uint _S5;
    switch(gl_GlobalInvocationID.x)
    {
    case 0U:
        {
            _S4 = true;
            break;
        }
    case 1U:
        {
            _S4 = false;
            _S5 = globalParams_0.layer_0;
            break;
        }
    default:
        {
            _S4 = false;
            _S5 = 2U;
            break;
        }
    }
    ivec3 _S6 = ivec3(ivec2(gl_GlobalInvocationID.xy), 0);
    vec4 _S7;
    if(_S4)
    {
        _S7 = Load_1(_S6);
    }
    else
    {
        _S7 = Load_2(_S5, _S6);
    }
    bool _S8 = true;
    vec4 sum_1 = sum_0 + _S7;
    int i_0 = 0;
    for(;;)
    {
        if(!(i_0 < globalParams_0.kind_0))
        {
            break;
        }
        ivec3 _S9 = ivec3(i_0, 0, 0);
        vec4 _S10;
        if(_S8)
        {
            _S10 = Load_1(_S9);
        }
        else
        {
            _S10 = Load_0(_S9);
        }
        _S8 = !_S8;
        sum_1 = sum_1 + _S10;
        i_0 = i_0 + 1;
    }
    uint _S11 = globalParams_0.layer_0 & 1U;
    vec4 _S12;
    if(globalParams_0.kind_0 == 1)
    {
        _S12 = day_0.weights_0[_S11];
    }
    else
    {
        _S12 = night_0.weights_0[_S11];
    }
    vec4 sum_2 = sum_1 + _S12;
    vec4 _S13;
    if(globalParams_0.layer_0 > 7U)
    {
        _S13 = textureLod(sky_0, vec2(0.5), 0.0);
    }
    else
    {
        _S13 = textureLod(ground_0, vec2(0.5), 0.0);
    }
    vec4 sum_3 = sum_2 + _S13;
    bool _S14 = globalParams_0.kind_0 > 3;
    uint _S15 = gl_GlobalInvocationID.x;
    uint _S16 = gl_GlobalInvocationID.y & 1U;
    vec4 _S17;
    if(_S14)
    {
        _S17 = first_0._data[_S15].weights_1[_S16];
    }
    else
    {
        _S17 = second_0._data[_S15].weights_1[_S16];
    }
    vec4 _S18 = _S17 + sum_3;
    if(_S14)
    {
        first_0._data[_S15].weights_1[_S16] = _S18;
    }
    else
    {
        second_0._data[_S15].weights_1[_S16] = _S18;
    }
    uint _S19 = gl_GlobalInvocationID.x;
    int _S20 = globalParams_0.kind_0;
    if(_S14)
    {
        first_0._data[_S19].count_1 = _S20;
    }
    else
    {
        second_0._data[_S19].count_1 = _S20;
    }
    colors_0._data[gl_GlobalInvocationID.x] = sum_3;
}
