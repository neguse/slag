#version 450

struct SLANG_ParameterGroup_Choice_0
{
    uint chosen_0;
};

layout(binding = 0)
layout(std140) uniform block_SLANG_ParameterGroup_Choice_0
{
    uint chosen_0;
} Choice_0;

layout(rgba32f)
layout(binding = 1)
uniform image2D colors_0;

layout(rgba32f)
layout(binding = 2)
uniform image2D all_0;

layout(r32f)
layout(binding = 3)
uniform writeonly image2D depths_0;

void lighten_0(inout float x_0)
{
    x_0 = x_0 + 1.0;
}

layout(local_size_x = 8, local_size_y = 8, local_size_z = 1) in;
void main()
{
    uvec2 _S1 = gl_GlobalInvocationID.xy;
    vec4 _S2 = imageLoad(colors_0, ivec2(_S1));
    imageStore(colors_0, ivec2(_S1), vec4(vec3(_S2.x, 0.5, _S2.z), _S2.w));
    uvec2 _S3 = gl_GlobalInvocationID.xy;
    vec4 _S4 = imageLoad(colors_0, ivec2(_S3));
    imageStore(colors_0, ivec2(_S3), vec4(mix(_S4.xyz, vec3(0.25), equal(uvec3(Choice_0.chosen_0), uvec3(0U, 1U, 2U))), _S4.w));
    uvec2 _S5 = gl_GlobalInvocationID.xy;
    vec4 _S6 = imageLoad(all_0, ivec2(_S5));
    vec4 _S7 = _S6;
    _S7.zx = mix(_S6.zx, vec2(0.75), equal(uvec2(Choice_0.chosen_0), uvec2(0U, 1U)));
    imageStore(all_0, ivec2(_S5), _S7);
    uvec2 _S8 = gl_GlobalInvocationID.xy;
    float _S9 = imageLoad(all_0, ivec2(_S8)).w;
    lighten_0(_S9);
    vec4 _S10 = imageLoad(all_0, ivec2(_S8));
    _S10.w = _S9;
    imageStore(all_0, ivec2(_S8), _S10);
    imageStore(colors_0, ivec2(gl_GlobalInvocationID.yx), vec4(vec3(gl_GlobalInvocationID), 0.0));
    imageStore(depths_0, ivec2(gl_GlobalInvocationID.xy), vec4(1.0, 0.0, 0.0, 0.0));
}
