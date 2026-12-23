#version 450
#extension GL_EXT_nonuniform_qualifier : require
#extension GL_EXT_samplerless_texture_functions : require

layout(std430, binding = 1) buffer StructuredBuffer_vec4_0
{
    vec4 _data[];
} colors_0;

layout(binding = 0, set = 1) uniform sampler _slang_resource_heap_0[];

layout(binding = 2, set = 1) uniform texture2D _slang_resource_heap_1[];

struct Material_0
{
    uvec2 base_0;
    uvec2 sampler_0;
    float scale_0;
};

struct GlobalParams_0
{
    Material_0 material_0;
    uvec2 details_0[2];
};

layout(std140, binding = 0) uniform block_GlobalParams_0
{
    Material_0 material_0;
    uvec2 details_0[2];
} globalParams_0;

vec4 read_0(uint t_0, vec2 at_0)
{
    return textureLod(sampler2D(_slang_resource_heap_1[t_0], _slang_resource_heap_0[globalParams_0.material_0.sampler_0.x]), at_0, 0.0);
}

vec4 Load_0(uint this_0, ivec3 location_0)
{
    return texelFetch(_slang_resource_heap_1[this_0], location_0.xy, location_0.z);
}

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    vec2 at_1 = vec2(gl_GlobalInvocationID.xy) * globalParams_0.material_0.scale_0;
    colors_0._data[gl_GlobalInvocationID.x] = read_0(globalParams_0.material_0.base_0.x, at_1) + read_0(globalParams_0.details_0[gl_GlobalInvocationID.x % 2U].x, at_1) + Load_0(globalParams_0.material_0.base_0.x, ivec3(ivec2(gl_GlobalInvocationID.xy), 0));
}
