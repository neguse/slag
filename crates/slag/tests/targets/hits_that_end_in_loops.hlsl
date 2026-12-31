RWStructuredBuffer<uint> opacity_0 : register(u0);

struct [raypayload] Seen_0
{
    uint count_0 : read(caller, anyhit, closesthit, miss) : write(caller, anyhit, closesthit, miss);
};

struct BuiltInTriangleIntersectionAttributes_0
{
    float2 barycentrics_0;
};

[shader("anyhit")]
void main(inout Seen_0 seen_0, BuiltInTriangleIntersectionAttributes_0 at_0)
{
    uint i_0 = PrimitiveIndex();
    bool _S1 = false;
    for(;;)
    {
        if(_S1)
        {
            if(opacity_0[i_0] > 200U)
            {
                AcceptHitAndEndSearch();
            }
            if(opacity_0[i_0] == 0U)
            {
                IgnoreHit();
            }
            i_0 = i_0 + 1U;
        }
        _S1 = true;
        if(!(i_0 < 100U))
        {
            break;
        }
        if(opacity_0[i_0] == 7U)
        {
            continue;
        }
        seen_0.count_0 = seen_0.count_0 + 1U;
    }
}
