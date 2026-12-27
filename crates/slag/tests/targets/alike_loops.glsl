#version 450

layout(std430, binding = 0) readonly buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} given_0;

layout(std430, binding = 1) buffer StructuredBuffer_uint_t_1
{
    uint _data[];
} found_0;

uint last_0(uint count_0, uint wanted_0, bool never_0)
{
    uint before_0 = 0U;
    uint x_0 = given_0._data[0];
    uint i_0 = 0U;
    for(;;)
    {
        if(never_0 || !(i_0 < count_0))
        {
            break;
        }
        if(given_0._data[i_0] == wanted_0)
        {
            break;
        }
        before_0 = x_0 + 7U;
        x_0 = x_0 * 3U + 1U;
        i_0 = i_0 + 1U;
    }
    return before_0;
}

uint own_0(uint count_1, uint thread_0)
{
    uint sum_0 = 0U;
    uint i_1 = 0U;
    for(;;)
    {
        if(!(i_1 < count_1))
        {
            break;
        }
        sum_0 = sum_0 * 3U + given_0._data[i_1 + thread_0];
        i_1 = i_1 + 1U;
    }
    return sum_0;
}

uint few_0()
{
    uint x_1 = 1U;
    uint i_2 = 0U;
    for(;;)
    {
        if(!(i_2 < 4U))
        {
            break;
        }
        x_1 = x_1 * given_0._data[i_2] + 1U;
        i_2 = i_2 + 1U;
    }
    return x_1;
}

layout(local_size_x = 8, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint _S1 = gl_GlobalInvocationID.x;
    found_0._data[gl_GlobalInvocationID.x] = last_0(given_0._data[1], given_0._data[2], ((_S1 * (_S1 + 1U)) & 1U) != 0U) + own_0(given_0._data[3], gl_GlobalInvocationID.x) + few_0();
}

#version 450

layout(location = 0)
in vec4 color_0;

layout(location = 0)
out vec4 entryPointParam_shade_0;

layout(std430, binding = 0) readonly buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} given_0;

uint last_0(uint count_0, uint wanted_0, bool never_0)
{
    uint before_0 = 0U;
    uint x_0 = given_0._data[0];
    uint i_0 = 0U;
    for(;;)
    {
        if(never_0 || !(i_0 < count_0))
        {
            break;
        }
        if(given_0._data[i_0] == wanted_0)
        {
            break;
        }
        before_0 = x_0 + 7U;
        x_0 = x_0 * 3U + 1U;
        i_0 = i_0 + 1U;
    }
    return before_0;
}

void main()
{
    uint _S1 = uint(gl_FragCoord.x);
    entryPointParam_shade_0 = color_0 * float(last_0(given_0._data[4], given_0._data[5], ((_S1 * (_S1 + 1U)) & 1U) != 0U));
}
