#version 460
#extension GL_EXT_ray_query : require

layout(binding = 0) uniform accelerationStructureEXT scene_0;

layout(std430, binding = 1) buffer block_SLANG_ParameterGroup_B_0
{
    vec4 o_0[];
} B_0;

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    rayQueryEXT q_0;
    rayQueryInitializeEXT(q_0, scene_0, 4U, 255U, vec3(gl_GlobalInvocationID), 0.0099999997764825821, vec3(0.0, 1.0, 0.0), 100.0);
    for(;;)
    {
        bool _S1 = rayQueryProceedEXT(q_0);
        if(!_S1)
        {
            break;
        }
        if(uint(rayQueryGetIntersectionTypeEXT(q_0, false)) == 0U)
        {
            rayQueryConfirmIntersectionEXT(q_0);
        }
        else
        {
            rayQueryGenerateIntersectionEXT(q_0, 2.0);
        }
    }
    if(uint(rayQueryGetIntersectionTypeEXT(q_0, true)) != 0U)
    {
        B_0.o_0[0] = vec4(rayQueryGetIntersectionBarycentricsEXT(q_0, true), rayQueryGetIntersectionTEXT(q_0, true), float(int(uint(rayQueryGetIntersectionPrimitiveIndexEXT(q_0, true)))));
    }
    B_0.o_0[1] = vec4(rayQueryGetIntersectionObjectToWorldEXT(q_0, true) * vec4(1.0, 2.0, 3.0, 1.0), 0.0);
}
