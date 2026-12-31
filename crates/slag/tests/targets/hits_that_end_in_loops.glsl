#version 460
#extension GL_EXT_ray_tracing : require

struct Seen_0
{
    uint count_0;
};

rayPayloadInEXT
Seen_0 seen_0;

layout(std430, binding = 0) buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} opacity_0;

void main()
{
    uint i_0 = uint(gl_PrimitiveID);
    bool _S1 = false;
    for(;;)
    {
        if(_S1)
        {
            if(opacity_0._data[i_0] > 200U)
            {
                terminateRayEXT;
            }
            if(opacity_0._data[i_0] == 0U)
            {
                ignoreIntersectionEXT;
            }
            i_0 = i_0 + 1U;
        }
        _S1 = true;
        if(!(i_0 < 100U))
        {
            break;
        }
        if(opacity_0._data[i_0] == 7U)
        {
            continue;
        }
        seen_0.count_0 = seen_0.count_0 + 1U;
    }
}
