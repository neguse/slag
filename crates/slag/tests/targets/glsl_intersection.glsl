#version 460
#extension GL_EXT_ray_tracing : require

struct Surface_0
{
    vec3 normal_0;
};

hitAttributeEXT
Surface_0 surface_0;

void main()
{
    surface_0.normal_0 = gl_ObjectRayDirectionEXT;
    bool _S1 = reportIntersectionEXT(1.5, 3U);
    if(_S1)
    {
        surface_0.normal_0 = vec3(2.0);
    }
    reportIntersectionEXT(2.5, 4U);
}
