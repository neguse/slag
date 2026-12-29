#version 450
#extension GL_EXT_null_initializer : require

int[5000] zeros_0()
{
    int x[5000] = {};
    return x;
}

struct List_0
{
    int numbers_0[5000];
    int count_0;
};

List_0 changed_0 = List_0(zeros_0(), 7);

layout(std430, binding = 0) buffer StructuredBuffer_int_t_0
{
    int _data[];
} result_0;

const int lists_count_0[2] = int[2](8, 9);

struct List_1
{
    int data_0[5000];
};

List_1 zeros_1()
{
    List_1 x = {};
    return x;
}

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    changed_0.numbers_0[gl_GlobalInvocationID.x] = 1;
    result_0._data[0] = int(uint(changed_0.numbers_0[gl_GlobalInvocationID.y]) + uint(changed_0.count_0));
    uint _S1 = gl_GlobalInvocationID.x;
    List_1 _S2;
    uint _S3 = 0U;
    for(;;)
    {
        if(!(_S3 < 5000U))
        {
            break;
        }
        _S2.data_0[_S3] = 0;
        _S3 = _S3 + 1U;
    }
    List_1 list_0 = _S2;
    int list_1 = lists_count_0[_S1];
    list_0.data_0[gl_GlobalInvocationID.x] = 1;
    result_0._data[1] = int(uint(list_0.data_0[gl_GlobalInvocationID.y]) + uint(list_1));
    List_1 list_2 = zeros_1();
    list_2.data_0[gl_GlobalInvocationID.x] = 1;
    result_0._data[2] = int(uint(list_2.data_0[gl_GlobalInvocationID.y]) + 10U);
}
