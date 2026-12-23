#version 450
#extension GL_EXT_samplerless_texture_functions : require

layout(binding = 0) uniform sampler2D base_0;

layout(binding = 1) uniform sampler2D layers_0[3];

layout(binding = 2) uniform sampler2DShadow shadow_0;

layout(binding = 3) uniform texture2D plain_0;

layout(binding = 4) uniform sampler smooth_0;

layout(std430, binding = 5) buffer StructuredBuffer_vec4_0
{
    vec4 _data[];
} colors_0;

void GetDimensions_0(out uint width_0, out uint height_0)
{
    uvec2 size_0 = uvec2(textureSize(base_0, 0));
    width_0 = size_0.x;
    height_0 = size_0.y;
}

vec4 Load_0(ivec3 location_0)
{
    return texelFetch(base_0, location_0.xy, location_0.z);
}

vec4 read_0(vec2 at_0)
{
    uint width_1;
    uint height_1;
    GetDimensions_0(width_1, height_1);
    return textureLod(base_0, at_0, 0.0) + Load_0(ivec3(ivec2(at_0 * vec2(float(width_1), float(height_1))), 0));
}

void GetDimensions_1(uint this_0, out uint width_2, out uint height_2)
{
    uvec2 size_1 = uvec2(textureSize(layers_0[this_0], 0));
    width_2 = size_1.x;
    height_2 = size_1.y;
}

vec4 Load_1(uint this_1, ivec3 location_1)
{
    return texelFetch(layers_0[this_1], location_1.xy, location_1.z);
}

vec4 read_1(uint t_0, vec2 at_1)
{
    uint width_3;
    uint height_3;
    GetDimensions_1(t_0, width_3, height_3);
    return textureLod(layers_0[t_0], at_1, 0.0) + Load_1(t_0, ivec3(ivec2(at_1 * vec2(float(width_3), float(height_3))), 0));
}

void GetDimensions_2(out uint width_4, out uint height_4)
{
    uvec2 size_2 = uvec2(textureSize(plain_0, 0));
    width_4 = size_2.x;
    height_4 = size_2.y;
}

vec4 Load_2(ivec3 location_2)
{
    return texelFetch(plain_0, location_2.xy, location_2.z);
}

vec4 read_2(vec2 at_2)
{
    uint width_5;
    uint height_5;
    GetDimensions_2(width_5, height_5);
    return textureLod(sampler2D(plain_0, smooth_0), at_2, 0.0) + Load_2(ivec3(ivec2(at_2 * vec2(float(width_5), float(height_5))), 0));
}

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    vec2 at_3 = vec2(gl_GlobalInvocationID.xy) * 0.25;
    vec4 _S1 = read_0(at_3);
    vec4 _S2 = read_1(1U, at_3);
    vec4 c_0 = _S1 + _S2;
    vec4 _S3 = read_2(at_3);
    colors_0._data[gl_GlobalInvocationID.x] = (c_0 + _S3) * textureLod(shadow_0, vec3(at_3, 0.5), 0.0);
}
