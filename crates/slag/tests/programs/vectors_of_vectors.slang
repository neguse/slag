// A vector with one element is that element, and one without elements holds nothing.

T sum<T : IFloat, let N : int>(vector<T, N> v)
{
    T all = T(0);
    for (int i = 0; i < N; i++)
        all = all + v[i];
    return all;
}

float weigh<let N : int>(vector<float, N> v) { return sum(v * 2 + 1); }

struct Sparse
{
    float a;
    vector<float, 0> nothing;
    float b;
}

void main()
{
    vector<vector<float, 4>, 1> one;
    one[0].wzyx = float4(4, 3, 2, 1);
    printf("%f %f %f\n", one.x.w, one[0].x, one.x.yz.y);

    vector<vector<float, 1>, 4> four;
    four.x = vector<float, 1>(1);
    four.y.x = 2;
    four.wz = vector<vector<float, 1>, 2>(3, 4);
    printf("%f %f\n", four.z.x, four.w.x);

    vector<vector<float, 1>, 1> single;
    single.x.x = 8;
    printf("%f\n", single[0][0]);

    Sparse s = {};
    s.a = 1;
    s.b = 2;
    Sparse t = s;
    printf("%f %f %f\n", t.a + t.b, weigh(t.nothing), weigh(float3(1, 2, 3)));
    printf("%d %d\n", sizeof(Sparse), sizeof(vector<float, 0>));
}
