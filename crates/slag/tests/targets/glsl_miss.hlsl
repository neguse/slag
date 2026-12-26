struct [raypayload] RayPayload_t_0
{
    float3 data_0 : read(caller, anyhit, closesthit, miss) : write(caller, anyhit, closesthit, miss);
};

[shader("miss")]
void main(inout RayPayload_t_0 color_0)
{
    color_0.data_0 = WorldRayDirection();
}
