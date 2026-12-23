static float scale_0;

RWStructuredBuffer<float> result_0 : register(u0);

struct GlobalParams_0
{
    int samples_0;
    uint has_shadows_0;
    float exposure_0;
    int filter_0;
    uint seed_0;
};

cbuffer globalParams_0 : register(b0)
{
    GlobalParams_0 globalParams_0;
}

float scale_1()
{
    return globalParams_0.exposure_0 / float(globalParams_0.samples_0);
}

[shader("compute")]
[numthreads(8, 1, 1)]
void compute_main(uint3 id_0 : SV_DispatchThreadID)
{
    scale_0 = scale_1();
    float sum_0 = 0.0f;
    int i_0 = int(0);
    for(;;)
    {
        if(!(i_0 < globalParams_0.samples_0))
        {
            break;
        }
        sum_0 = sum_0 + float(i_0) * scale_0;
        i_0 = i_0 + 1L;
    }
    float sum_1;
    if(bool(globalParams_0.has_shadows_0))
    {
        sum_1 = sum_0 * 0.5f;
    }
    else
    {
        sum_1 = sum_0;
    }
    float sum_2;
    switch(globalParams_0.filter_0)
    {
    case int(0):
        {
            sum_2 = sum_1;
            break;
        }
    case 1L:
        {
            sum_2 = sum_1 + 1.0f;
            break;
        }
    default:
        {
            sum_2 = -sum_1;
            break;
        }
    }
    result_0[id_0.x] = sum_2 + float(globalParams_0.seed_0 & 7U);
}
