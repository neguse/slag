struct Box_0
{
    float after_0;
};

groupshared Box_0 shared_0[3L];

struct Box_1
{
    float after_1;
};

struct SLANG_ParameterGroup_Given_0
{
    Box_1 given_0;
    float factor_0;
};

cbuffer Given_0 : register(b0)
{
    SLANG_ParameterGroup_Given_0 Given_0;
}

RWStructuredBuffer<float> result_0 : register(u0);

struct Box_2
{
    float after_2;
};

RWStructuredBuffer<Box_2> boxes_0 : register(u1);

void take_0(inout float y_0)
{
    y_0 = y_0 + 1.0f;
}

void change_0(float y_1)
{
    result_0[1L] = y_1;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void compute(uint3 id_0 : SV_DispatchThreadID)
{
    float sum_0 = Given_0.given_0.after_1 * Given_0.factor_0;
    take_0(sum_0);
    change_0(sum_0);
    shared_0[id_0.x % 3U].after_0 = 2.0f;
    boxes_0[id_0.x].after_2 = shared_0[int(0)].after_0;
    result_0[int(0)] = boxes_0[1L].after_2 + 0.0f;
}
