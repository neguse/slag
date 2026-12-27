ByteAddressBuffer weights_0 : register(t0);

RWStructuredBuffer<float> results_0 : register(u0);

struct Request_0
{
    uint place_0;
};

vector<float, 4> _productByLoops_0(vector<float, 4> input_0, int inputKind_0, int matrixOffset_0, int matrixKind_0, int k_0, int order_0, bool transposed_0, uint stride_0)
{
    vector<float, 4> result_0 = (vector<float, 4>)0.0f;
    int j_0 = int(0);
    for(;;)
    {
        if(!(j_0 < 4L))
        {
            break;
        }
        float x_0 = input_0[j_0];
        int i_0 = int(0);
        for(;;)
        {
            if(!(i_0 < 4L))
            {
                break;
            }
            result_0[i_0] = result_0[i_0] + asfloat(weights_0.Load(uint(matrixOffset_0) + uint(i_0 * 16L + j_0 * 4L))) * x_0;
            i_0 = i_0 + 1L;
        }
        j_0 = j_0 + 1L;
    }
    return result_0;
}

[shader("node")][NodeLaunch("thread")]
void run(ThreadNodeInputRecord<Request_0> wanted_0)
{
    uint place_1 = wanted_0.Get().place_0;
    vector<float, 4> output_0 = _productByLoops_0(weights_0.Load<vector<float, 4> >(0U), 3L, 64L, 3L, 4L, int(0), false, 16U);
    results_0[place_1] = output_0[place_1 & 3U];
}
