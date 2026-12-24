#version 450
#extension GL_EXT_demote_to_helper_invocation : require

layout(location = 0)
in float cut_0;

layout(location = 0)
out vec4 entryPointParam_shade_0;

layout(std430, binding = 0) buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} seen_0;

void main()
{
    if(cut_0 < 0.5)
    {
        demote;
    }
    float slope_0 = dFdx(cut_0);
    vec4 _S1;
    if(helperInvocationEXT())
    {
        _S1 = vec4(0.0);
    }
    else
    {
        seen_0._data[uint(gl_FragCoord.x)] = 1U;
        _S1 = vec4(slope_0);
    }
    entryPointParam_shade_0 = _S1;
}
