#version 450
#extension GL_EXT_nonuniform_qualifier : require

struct Object_0
{
    uvec2 values_0;
    uvec2 light_0;
    uint texture_0;
};

layout(std430, binding = 0) readonly buffer StructuredBuffer_Object_0
{
    Object_0 _data[];
} objects_0;

layout(std430, binding = 1) buffer StructuredBuffer_vec4_0
{
    vec4 _data[];
} colors_0;

layout(std430, binding = 2, set = 1) buffer StructuredBuffer_float_0
{
    float _data[];
} _slang_resource_heap_0[];

struct Light_0
{
    vec3 color_0;
    float power_0;
};

layout(std140, binding = 2, set = 1) uniform block_Light_0
{
    vec3 color_0;
    float power_0;
} _slang_resource_heap_1[];

layout(binding = 2, set = 1) uniform texture2D _slang_resource_heap_2[];

layout(binding = 0, set = 1) uniform sampler _slang_resource_heap_3[];

layout(std430, binding = 2, set = 1) readonly buffer ByteAddressBuffer_0
{
    uint _data[];
} _slang_resource_heap_4[];

vec4 pick_0(uint t_0, uint s_0)
{
    return textureLod(sampler2D(_slang_resource_heap_2[t_0], _slang_resource_heap_3[s_0]), vec2(0.5), 0.0);
}

bool all_0(bvec2 x_0)
{
    return all(x_0);
}

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint _S1 = gl_GlobalInvocationID.x;
    uvec2 _S2 = objects_0._data[_S1].values_0;
    uvec2 value_0 = objects_0._data[_S1].light_0;
    uint index_0 = objects_0._data[_S1].texture_0;
    uint _S3 = nonuniformEXT(_S2.x);
    _slang_resource_heap_0[_S3]._data[gl_LocalInvocationIndex] = _slang_resource_heap_0[_S3]._data[gl_LocalInvocationIndex] + _slang_resource_heap_1[value_0.x].power_0;
    colors_0._data[gl_GlobalInvocationID.x] = pick_0(index_0, 0U) * vec4(_slang_resource_heap_1[value_0.x].color_0, uintBitsToFloat(_slang_resource_heap_4[nonuniformEXT(gl_GlobalInvocationID.y)]._data[1U]));
    if(all_0(equal(_S2, uvec2(0U))))
    {
        colors_0._data[gl_GlobalInvocationID.x] = vec4(0.0);
    }
}
