RWStructuredBuffer<float> sums_0 : register(u0);

struct Pair_0
{
    float a_0;
    float b_0;
};

float sum_of_0(Pair_0 p_0)
{
    return p_0.a_0 + p_0.b_0;
}

[shader("compute")]
[numthreads(4, 1, 1)]
void main(uint3 at_0 : SV_DispatchThreadID)
{
    Pair_0 p_1 = { float(at_0.x), 0.5f };
    uint _S1 = at_0.x;
    float _S2 = sum_of_0(p_1);
    sums_0[_S1] = _S2;
}
