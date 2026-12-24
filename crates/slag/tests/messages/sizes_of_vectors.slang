// Vectors have 1 to 4 components, and matrices as many rows and columns.
RWStructuredBuffer<vector<float, 8>> wide;
struct Weights { matrix<float, 5, 2> all; }

[shader("compute")] [numthreads(1, 1, 1)]
void main()
{
    Weights w = {};
    vector<int, 0> nothing;
    vector<float, 6> v = 1.0;
    wide[0] = v[0] + w.all[0][0];
}
