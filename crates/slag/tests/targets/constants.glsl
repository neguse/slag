#version 450

layout(constant_id = 4)
const int samples_0 = 4;

layout(constant_id = 1)
const bool has_shadows_0 = true;

layout(constant_id = 2)
const float exposure_0 = 1.5;

layout(constant_id = 3)
const int filter_0 = 1;

layout(constant_id = 0)
const uint seed_0 = 0U;

float scale_0;

layout(std430, binding = 2, set = 1) buffer StructuredBuffer_float_t_0
{
    float _data[];
} result_0;

float scale_1()
{
    return exposure_0 / float(samples_0);
}

layout(local_size_x = 8, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint _S1 = gl_GlobalInvocationID.x;
    bool never_0 = ((_S1 * (_S1 + 1U)) & 1U) != 0U;
    scale_0 = scale_1();
    float sum_0 = 0.0;
    int i_0 = 0;
    for(;;)
    {
        if(never_0 || !(i_0 < samples_0))
        {
            break;
        }
        sum_0 = sum_0 + float(i_0) * scale_0;
        i_0 = i_0 + 1;
    }
    float sum_1;
    if(has_shadows_0)
    {
        sum_1 = sum_0 * 0.5;
    }
    else
    {
        sum_1 = sum_0;
    }
    float sum_2;
    switch(filter_0)
    {
    case 0:
        {
            sum_2 = sum_1;
            break;
        }
    case 1:
        {
            sum_2 = sum_1 + 1.0;
            break;
        }
    default:
        {
            sum_2 = -sum_1;
            break;
        }
    }
    result_0._data[gl_GlobalInvocationID.x] = sum_2 + float(seed_0 & 7U);
}
