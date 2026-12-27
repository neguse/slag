#version 450

struct List_0
{
    float data_0[3];
};

List_0 offsets_0 = List_0(float[3](0.5, 1.0, 2.0));

layout(std430, binding = 0) buffer StructuredBuffer_float_t_0
{
    float _data[];
} result_0;

struct List_1
{
    float data_1[4];
};

struct Light_0
{
    int kind_0;
    vec4 at_2;
};

struct Lights_0
{
    float scale_0;
    Light_0 all_0[2];
};

struct List_2
{
    Light_0 data_2[2];
};

void add_0(inout List_1 numbers_0, uint k_0, float x_0)
{
    numbers_0.data_1[k_0] = numbers_0.data_1[k_0] + x_0;
    uint _S1 = k_0 % 3U;
    offsets_0.data_0[_S1] = offsets_0.data_0[_S1] + x_0;
}

float at_0(List_1 numbers_1, uint k_1)
{
    return numbers_1.data_1[k_1] + offsets_0.data_0[k_1 % 3U];
}

Lights_0 near_0(vec3 at_1)
{
    List_2 l_0;
    float l_1 = at_1.x;
    int i_0 = 0;
    for(;;)
    {
        if(!(i_0 < 2))
        {
            break;
        }
        l_0.data_2[i_0].kind_0 = i_0;
        l_0.data_2[i_0].at_2 = vec4(at_1 * float(i_0), 0.0);
        i_0 = i_0 + 1;
    }
    return Lights_0(l_1, l_0.data_2);
}

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    List_1 numbers_2 = List_1(float[4](1.0, 2.0, 3.0, 4.0));
    if(gl_GlobalInvocationID.y == 1U)
    {
        numbers_2.data_1[1] = 9.0;
    }
    add_0(numbers_2, gl_GlobalInvocationID.x, 0.25);
    result_0._data[0] = at_0(numbers_2, gl_GlobalInvocationID.z);
    List_2 first_0 = List_2(near_0(vec3(gl_GlobalInvocationID)).all_0);
    List_2 second_0 = first_0;
    second_0.data_2[1].kind_0 = 7;
    result_0._data[1] = first_0.data_2[gl_GlobalInvocationID.x].at_2.y + float(second_0.data_2[gl_GlobalInvocationID.x].kind_0);
    vec4 corners_0[3] = vec4[3](vec4(float(gl_GlobalInvocationID.x)), vec4(float(gl_GlobalInvocationID.y)), vec4(float(gl_GlobalInvocationID.z)));
    result_0._data[2] = corners_0[gl_GlobalInvocationID.x].w;
}
