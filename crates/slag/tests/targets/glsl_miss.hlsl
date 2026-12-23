struct RayPayload_t_0
{
    float3 data_0;
};

float3 get_0()
{
    return WorldRayDirection();
}

[shader("miss")]
void main(inout RayPayload_t_0 color_0)
{
    color_0.data_0 = get_0();
}
