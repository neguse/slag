#version 460
#extension GL_EXT_ray_query : require
#extension GL_NV_linear_swept_spheres : require
#extension GL_EXT_ray_tracing_position_fetch : require
#extension GL_NV_cluster_acceleration_structure : require

layout(binding = 0)
uniform accelerationStructureEXT scene_0;

layout(std430, binding = 1) buffer StructuredBuffer_vec4_t_0
{
    vec4 _data[];
} results_0;

struct List_0
{
    vec3 data_0[3];
};

mat2x4 _swept_0(vec3 ends_0[2], float radii_0[2])
{
    return mat2x4(vec4(ends_0[0], radii_0[0]), vec4(ends_0[1], radii_0[1]));
}

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    rayQueryEXT query_0;
    rayQueryInitializeEXT(query_0, scene_0, 0U, 255U, vec3(0.0), 0.0, vec3(0.0, 0.0, 1.0), 100.0);
    for(;;)
    {
        bool _S1 = rayQueryProceedEXT(query_0);
        if(!_S1)
        {
            break;
        }
        if(rayQueryIsSphereHitNV(query_0, false))
        {
            rayQueryGenerateIntersectionEXT(query_0, rayQueryGetIntersectionSphereRadiusNV(query_0, false));
        }
        else
        {
            if(!rayQueryGetIntersectionCandidateAABBOpaqueEXT(query_0))
            {
                rayQueryGenerateIntersectionEXT(query_0, 1.0);
            }
        }
    }
    vec3 _S2[3];
    rayQueryGetIntersectionTriangleVertexPositionsEXT(query_0, true, _S2);
    List_0 corners_0 = List_0(_S2);
    results_0._data[0] = vec4(corners_0.data_0[gl_GlobalInvocationID.x], float(int(uint(rayQueryGetIntersectionClusterIdNV(query_0, true)))));
    results_0._data[1] = vec4(float(uint(rayQueryGetIntersectionInstanceShaderBindingTableRecordOffsetEXT(query_0, true))));
    if(rayQueryIsLSSHitNV(query_0, true))
    {
        vec3 _S3[2];
        rayQueryGetIntersectionLSSPositionsNV(query_0, true, _S3);
        float _S4[2];
        rayQueryGetIntersectionLSSRadiiNV(query_0, true, _S4);
        mat2x4 _S5 = _swept_0(_S3, _S4);
        results_0._data[2] = _S5[1] * rayQueryGetIntersectionLSSHitValueNV(query_0, true);
    }
}
