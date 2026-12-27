#version 450
#extension GL_EXT_shader_explicit_arithmetic_types_float16 : require
#extension GL_EXT_shader_16bit_storage : require

const float scales_0[3] = float[3](1.0, 2.0, 4.0);

layout(std430, binding = 0) buffer StructuredBuffer_float_t_0
{
    float _data[];
} o_0;

const vec2 kernel_0[3] = vec2[3](vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(1.0));

const float steps_0[2][4] = float[2][4](float[4](1.0, 2.0, 3.0, 4.0), float[4](5.0, 6.0, 7.0, 8.0));

const float steep_0[2][2] = float[2][2](float[2](1.0, 2.0), float[2](3.0, 4.0));

const float falloff_0[2][3] = float[2][3](float[3](1.0, 2.0, 4.0), float[3](1.0, 3.0, 4.0));

const float16_t bones_weights_0[6] = float16_t[6](0.5HF, 0.25HF, 0.25HF, 1.0HF, 0.0HF, 0.0HF);

const bool bones_isFixed_0[2] = bool[2](true, false);

const vec3 bones_at_0[2] = vec3[2](vec3(1.0, 2.0, 3.0), vec3(4.0, 5.0, 6.0));

struct Bone_0
{
    float16_t weights_0[3];
    uint isFixed_0;
    vec4 at_0;
};

float sum_0(Bone_0 b_0)
{
    float _S1;
    if(bool(b_0.isFixed_0))
    {
        _S1 = b_0.at_0.x;
    }
    else
    {
        _S1 = float(b_0.weights_0[0] + b_0.weights_0[1] + b_0.weights_0[2]);
    }
    return _S1;
}

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint i_0 = gl_GlobalInvocationID.x;
    uint k_0 = gl_GlobalInvocationID.y;
    uint steps_1 = i_0 == 0U ? 0U : 1U;
    uint n_0 = 0U;
    uint steep_1 = 0U;
    for(;;)
    {
        if(!(n_0 < k_0))
        {
            break;
        }
        n_0 = n_0 + 1U;
        steep_1 = 1U;
    }
    uint falloff_1 = k_0 == 1U ? 1U : 0U;
    uint row_0 = i_0 % 2U;
    uint _S2 = 8U * i_0;
    uint _S3 = k_0 % 3U;
    uint _S4 = row_0 * 3U + _S3;
    o_0._data[_S2] = float(bones_weights_0[_S4]);
    uint _S5 = _S2 + 1U;
    float _S6;
    if(bones_isFixed_0[row_0])
    {
        _S6 = bones_at_0[k_0 % 2U][i_0 % 3U];
    }
    else
    {
        _S6 = scales_0[_S3];
    }
    o_0._data[_S5] = _S6;
    o_0._data[_S2 + 2U] = kernel_0[(i_0 + k_0) % 3U].y;
    o_0._data[_S2 + 3U] = steps_0[steps_1][k_0 % 4U];
    uint _S7 = k_0 % 2U;
    o_0._data[_S2 + 4U] = steep_0[steep_1][_S7];
    uint _S8 = _S7 * 3U;
    o_0._data[_S2 + 5U] = sum_0(Bone_0(float16_t[3](bones_weights_0[_S8], bones_weights_0[_S8 + 1U], bones_weights_0[_S8 + 2U]), uint(bones_isFixed_0[_S7]), vec4(bones_at_0[_S7], 0.0)));
    o_0._data[_S2 + 6U] = 1.0;
    o_0._data[_S2 + 7U] = falloff_0[falloff_1][_S3] * float(bones_weights_0[_S4]);
}
