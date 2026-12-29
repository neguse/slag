#version 450

struct Range_0
{
    float low_0;
    float high_0;
};

Range_0 range_0 = Range_0(0.0, 1.0);

struct Counter_0
{
    int next_0;
    int step_0;
};

Counter_0 counter_0 = Counter_0(7, 2);

layout(std430, binding = 0) buffer StructuredBuffer_float_t_0
{
    float _data[];
} result_0;

int next_1()
{
    counter_0.next_0 = int(uint(counter_0.next_0) + uint(counter_0.step_0));
    return counter_0.next_0;
}

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    if(gl_GlobalInvocationID.x > 3U)
    {
        int _S1 = next_1();
        range_0.low_0 = float(_S1);
    }
    uint _S2 = gl_GlobalInvocationID.x;
    float _S3 = range_0.low_0 + range_0.high_0;
    int _S4 = next_1();
    result_0._data[_S2] = _S3 + float(_S4);
}
