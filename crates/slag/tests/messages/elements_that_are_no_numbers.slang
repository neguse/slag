// targets: hlsl
RWStructuredBuffer<float> output;
vector<T, 2> both<T>(T x) { vector<T, 2> v; v[0] = x; v[1] = x; return v; }

[shader("compute")] [numthreads(1, 1, 1)]
void nests()
{
    output[0] = both(float2(1, 2))[0][1];
}
