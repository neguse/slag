#version 460
#extension GL_EXT_ray_query : require

rayQueryEXT shared_search_0;

layout(binding = 0)
uniform accelerationStructureEXT scene_0;

struct SLANG_ParameterGroup_Hits_0
{
    uint count_0;
    float nearest_0;
};

layout(std430, binding = 1) buffer block_SLANG_ParameterGroup_Hits_0
{
    uint count_0;
    float nearest_0;
} Hits_0;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint _S1 = gl_GlobalInvocationID.x;
    bool never_0 = ((_S1 * (_S1 + 1U)) & 1U) != 0U;
    rayQueryInitializeEXT(shared_search_0, scene_0, 1U, 255U, vec3(gl_GlobalInvocationID), 0.0, vec3(0.0, 0.0, 1.0), 100.0);
    for(;;)
    {
        bool _S2 = rayQueryProceedEXT(shared_search_0);
        bool _S3;
        if(!_S2)
        {
            _S3 = false;
        }
        else
        {
            Hits_0.count_0 = Hits_0.count_0 + 1U;
            _S3 = true;
        }
        if(never_0 || !_S3)
        {
            break;
        }
    }
    rayQueryEXT own_0;
    rayQueryInitializeEXT(own_0, scene_0, 1U, 255U, vec3(1.0), 0.0, vec3(0.0, 0.0, 1.0), 100.0);
    bool _S4 = rayQueryProceedEXT(own_0);
    if(!(!_S4))
    {
        Hits_0.count_0 = Hits_0.count_0 + 1U;
    }
    Hits_0.nearest_0 = rayQueryGetIntersectionTEXT(shared_search_0, true) + rayQueryGetIntersectionTEXT(own_0, true);
}
