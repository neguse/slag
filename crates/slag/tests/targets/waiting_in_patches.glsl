#version 450
#extension GL_KHR_memory_scope_semantics : require

layout(vertices = 3) out;

layout(std430, binding = 0) buffer StructuredBuffer_vec4_t_0
{
    vec4 _data[];
} places_0;

void main()
{
    places_0._data[gl_InvocationID] = gl_in[gl_InvocationID].gl_Position;
    controlBarrier(gl_ScopeWorkgroup, gl_ScopeDevice, gl_StorageSemanticsImage | gl_StorageSemanticsBuffer, gl_SemanticsAcquireRelease);
    gl_out[gl_InvocationID].gl_Position = places_0._data[(uint(gl_InvocationID) + 1U) % 3U];
    barrier();
    if(uint(gl_InvocationID) == 0U)
    {
        gl_TessLevelOuter[0] = 1.0;
        gl_TessLevelOuter[1] = 1.0;
        gl_TessLevelOuter[2] = 1.0;
        gl_TessLevelOuter[3] = 0.0;
        gl_TessLevelInner[0] = 1.0;
        gl_TessLevelInner[1] = 0.0;
    }
}
