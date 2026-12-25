#version 450
#extension GL_EXT_samplerless_texture_functions : require

layout(binding = 0)
uniform texture2D first_0;

layout(binding = 2)
uniform texture2D second_0;

struct Material_0
{
    vec4 color_0;
};

layout(binding = 6)
layout(std140) uniform block_Material_0
{
    vec4 color_0;
} material_0;

layout(binding = 8)
uniform texture2D material_base_0[1];

layout(std430, binding = 9) buffer StructuredBuffer_vec4_t_0
{
    vec4 _data[];
} result_0;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    vec4 sum_0 = texelFetch(first_0, ivec2(0), 0) + texelFetch(second_0, ivec2(0), 0);
    int i_0 = 0;
    for(;;)
    {
        if(!(i_0 < 0))
        {
            break;
        }
        sum_0 = sum_0 + (vec4(0.0) + vec4(0.0)) + (vec4(0.0) + vec4(0.0));
        i_0 = i_0 + 1;
    }
    result_0._data[0] = sum_0 + material_0.color_0 + texelFetch(material_base_0[0U], ivec2(0), 0);
}
