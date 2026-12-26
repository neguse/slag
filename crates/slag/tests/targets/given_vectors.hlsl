RWStructuredBuffer<float> result_0 : register(u0);

struct GlobalParams_0
{
    float weights_0[4L];
};

cbuffer globalParams_0 : register(b0)
{
    GlobalParams_0 globalParams_0;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void compute(uint3 id_0 : SV_DispatchThreadID)
{
    result_0[int(0)] = globalParams_0.weights_0[id_0.x] + globalParams_0.weights_0[2U];
}
