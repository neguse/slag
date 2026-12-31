#version 450

layout(std430, binding = 0) buffer StructuredBuffer_int_t_0
{
    int _data[];
} numbers_0;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint _S1 = gl_GlobalInvocationID.x;
    bool never_0 = ((_S1 * (_S1 + 1U)) & 1U) != 0U;
    int i_0 = 0;
    for(;;)
    {
        if(never_0 || !(i_0 < 10))
        {
            break;
        }
        numbers_0._data[5] = int(uint(numbers_0._data[5]) + uint(i_0));
        bool _S2 = i_0 == 3;
        int _S3;
        for(;;)
        {
            if(_S2)
            {
                if(numbers_0._data[0] == 5)
                {
                    if(numbers_0._data[1] == 6)
                    {
                        _S3 = 1;
                        break;
                    }
                    numbers_0._data[2] = 1;
                }
                else
                {
                    numbers_0._data[3] = 2;
                }
                numbers_0._data[4] = i_0;
                _S3 = i_0;
                break;
            }
            else
            {
                _S3 = 4;
                break;
            }
        }
        i_0 = i_0 + _S3;
    }
}
