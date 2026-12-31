#version 450
#extension GL_KHR_memory_scope_semantics : require

shared mat2x3 sums_0;

struct Tuple_0
{
    uint value0_0;
    float value1_0;
    ivec2 value2_0;
};

shared Tuple_0 found_0;

struct Held_0
{
    vec3 columns_0[2];
    vec3 rows_0[2];
    ivec2 pair_0;
};

layout(std430, binding = 0) buffer StructuredBuffer_Held_t_0
{
    Held_0 _data[];
} held_0;

layout(std430, binding = 1) buffer StructuredBuffer_float_t_0
{
    float _data[];
} given_0;

void count_0(out uint n_0)
{
    n_0 = 3U;
}

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    switch(gl_LocalInvocationIndex)
    {
    case 0U:
        {
            held_0._data[0].columns_0[0].y = given_0._data[0];
            float _S1 = given_0._data[1];
            held_0._data[0].rows_0[0].y = given_0._data[0];
            held_0._data[0].rows_0[1].z = _S1;
            sums_0[0].x = given_0._data[0];
            found_0.value0_0 = 1U;
            uint _S2;
            count_0(_S2);
            held_0._data[0].pair_0.x = int(_S2);
            break;
        }
    case 1U:
        {
            vec2 _S3 = vec2(held_0._data[0].columns_0[0U].x, held_0._data[0].columns_0[1U].y) + given_0._data[1];
            held_0._data[0].columns_0[0].x = _S3.x;
            held_0._data[0].columns_0[1].y = _S3.y;
            held_0._data[0].rows_0[0].z = given_0._data[1];
            float _S4 = given_0._data[1];
            sums_0[0].y = _S4;
            sums_0[1].z = _S4;
            float _S5 = given_0._data[0];
            found_0.value2_0 = ivec2(1, 2);
            found_0.value1_0 = _S5;
            uint _S6;
            count_0(_S6);
            held_0._data[0].pair_0.y = int(_S6);
            break;
        }
    default:
        {
            break;
        }
    }
    controlBarrier(gl_ScopeWorkgroup, gl_ScopeWorkgroup, gl_StorageSemanticsShared, gl_SemanticsAcquireRelease);
    uint _S7 = gl_LocalInvocationIndex + 1U;
    mat2x3 _S8 = sums_0;
    held_0._data[_S7].rows_0[0U] = _S8[0U];
    held_0._data[_S7].rows_0[1U] = _S8[1U];
    held_0._data[_S7].pair_0 = found_0.value2_0 + int(found_0.value0_0) + int(found_0.value1_0);
}
