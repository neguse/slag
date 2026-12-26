struct [raypayload] RayPayload_t_0
{
    float4 data_0 : read(caller, anyhit, closesthit, miss) : write(caller, anyhit, closesthit, miss);
};

struct HitAttributes_t_0
{
    float2 data_1;
};

[shader("anyhit")]
void main(inout RayPayload_t_0 count_0, HitAttributes_t_0 place_0)
{
    count_0.data_0.x = count_0.data_0.x + place_0.data_1.x;
    if(count_0.data_0.x > 3.0f)
    {
        IgnoreHit();
    }
    if(place_0.data_1.y > 0.25f)
    {
        AcceptHitAndEndSearch();
    }
    count_0.data_0.yz = place_0.data_1;
}
