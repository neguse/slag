#version 460
#extension GL_EXT_ray_tracing : require

layout(location = 3) rayPayloadInEXT
vec4 count_0;

hitAttributeEXT
vec2 place_0;

void add_0(float some_0)
{
    count_0.x = count_0.x + some_0;
    if(count_0.x > 3.0)
    {
        ignoreIntersectionEXT;
    }
}

void main()
{
    add_0(place_0.x);
    if(place_0.y > 0.25)
    {
        terminateRayEXT;
    }
    count_0.yz = place_0;
}
