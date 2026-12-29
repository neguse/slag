struct Range_0
{
    float low_0;
    float high_0;
};

static Range_0 range_0 = { 0.0f, 1.0f };

struct Counter_0
{
    int next_0;
    int step_0;
};

static Counter_0 counter_0 = { 7L, 2L };

RWStructuredBuffer<float> result_0 : register(u0);

int next_1()
{
    counter_0.next_0 = int(uint(counter_0.next_0) + uint(counter_0.step_0));
    return counter_0.next_0;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void run(uint3 id_0 : SV_DispatchThreadID)
{
    if(id_0.x > 3U)
    {
        int _S1 = next_1();
        range_0.low_0 = float(_S1);
    }
    uint _S2 = id_0.x;
    float _S3 = range_0.low_0 + range_0.high_0;
    int _S4 = next_1();
    result_0[_S2] = _S3 + float(_S4);
}
