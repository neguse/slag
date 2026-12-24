struct Node_0
{
    uint2 scene_0;
    uint mask_0;
};

StructuredBuffer<Node_0> nodes_0 : register(t0);

RWStructuredBuffer<float> distances_0 : register(u0);

struct GlobalParams_0
{
    uint2 world_0;
};

cbuffer globalParams_0 : register(b0)
{
    GlobalParams_0 globalParams_0;
}

float nearest_0(uint scene_1, uint mask_1)
{
    RayQuery<1U> query_0;
    RaytracingAccelerationStructure _S1 = RaytracingAccelerationStructure(ResourceDescriptorHeap[NonUniformResourceIndex(scene_1)]);
    RayDesc _S2 = { (float3)0.0f, 0.0f, float3(0.0f, 0.0f, 1.0f), 100.0f };
    query_0.TraceRayInline(_S1, 1U, mask_1, _S2);
    query_0.Proceed();
    return query_0.CommittedRayT();
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id_0 : SV_DispatchThreadID)
{
    uint _S3 = globalParams_0.world_0.x;
    uint _S4;
    if(nodes_0[id_0.x].mask_0 != 0U)
    {
        _S4 = nodes_0[id_0.x].scene_0.x;
    }
    else
    {
        _S4 = _S3;
    }
    uint _S5 = id_0.x;
    float _S6 = nearest_0(_S4, 255U);
    distances_0[_S5] = _S6;
}
