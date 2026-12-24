#version 450
#extension GL_EXT_spirv_intrinsics : require

layout(location = 0)
in vec2 uv_0;

layout(location = 0)
out vec4 entryPointParam_pixel_0;

layout(std430, binding = 0) buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} counts_0;

spirv_instruction(id = 35, set = "GLSL.std.450")
float split_0(float _0, spirv_by_reference float _1);

spirv_instruction(extensions = ["SPV_KHR_subgroup_vote"], capabilities = [4431], id = 4428)
bool in_all_0(bool _0);

spirv_instruction(extensions = ["SPV_EXT_demote_to_helper_invocation"], capabilities = [5379], id = 5380)
void drop_0();

spirv_instruction(id = 234)
uint count_0(spirv_by_reference uint _0, uint _1, uint _2, uint _3);

spirv_instruction(id = 12, set = "GLSL.std.450")
vec2 to_degrees_0(vec2 _0);

spirv_instruction(id = 81)
float part_0(vec2 _0, spirv_literal int _1);

spirv_instruction(id = 8, set = "GLSL.std.450")
float down_0(float _0);

void main()
{
    float whole_0;
    float rest_0 = split_0(uv_0.x, whole_0);
    bool _S1 = in_all_0(rest_0 > 0.5);
    if(_S1)
    {
        drop_0();
    }
    uint before_0 = count_0(counts_0._data[1], 1U, 0U, 2U);
    vec2 _S2 = to_degrees_0(uv_0);
    float _S3 = rest_0 + whole_0;
    float _S4 = part_0(uv_0, 1);
    float _S5 = _S3 + _S4;
    float _S6 = down_0(uv_0.y);
    entryPointParam_pixel_0 = vec4(_S2, _S5, _S6 + float(before_0));
}
