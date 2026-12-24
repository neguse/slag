struct RayPayload_t_0
{
    float3 data_0;
};

[shader("miss")]
void main(inout RayPayload_t_0 color_0)
{
    color_0.data_0 = WorldRayDirection();
}
