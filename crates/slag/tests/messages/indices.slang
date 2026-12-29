// Indices that are wrong only with some generic arguments.
int element<let N : int>(int a[N]) { return a[2]; }
int component<let N : int>(vector<int, N> v) { return v[2]; }
int row<let N : int>(matrix<int, N, 2> m) { return m[2][1]; }
int inside<let N : int>(int i)
{
    int a[3] = {1, 2, 3};
    a[N] = 4;
    a[i] = 5;
    if (N < 3)
        return a[N];
    return 0;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    int a[3] = {1, 2, 3};
    int b[2] = {1, 2};
    int c[1] = {1};
    int x = element(a) + element(b) + element(c);
    x += component(int3(1)) + component(int2(1));
    x += row(int3x2(1)) + row(int2x2(1));
    x += inside<1>(2) + inside<3>(1);
    printf("%d", x);
}
