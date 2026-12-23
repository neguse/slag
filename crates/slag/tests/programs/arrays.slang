// Every call says how long an array is that a function takes without a length.
int digits(int a[])
{
    int r = 0;
    for (int i = 0; i < a.getCount(); i++)
        r = r * 10 + a[i];
    return r;
}
T last<T>(T a[]) { return a[a.getCount() - 1]; }
int both(int a[], int b[]) { return digits(a) * 100 + digits(b); }
int known<let N : int>(int a[N], int b[]) { return N * 10 + b.getCount(); }
void raise(inout int a[], int by)
{
    for (int i = 0; i < a.getCount(); i++)
        a[i] += by;
}
int rows(int a[][3]) { return a.getCount() * 10 + a[1][2]; }

typedef int Row[];
int named(Row a) { return a.getCount(); }

interface ISum { int sum(float a[]); static int count(int a[]); }
struct Sum : ISum
{
    int scale;
    int sum(float a[])
    {
        float r = 0;
        for (int i = 0; i < a.getCount(); i++)
            r += a[i];
        return int(r) * scale;
    }
    static int count(int a[]) { return a.getCount() * 2; }
}
int use<S : ISum>(S s)
{
    float a[4] = { 1, 2, 3, 4 };
    int b[2] = { 1, 2 };
    return s.sum(a) * 100 + S.count(b);
}

// An array of matrices that are stored in another order is converted one by one.
struct Matrices
{
    row_major float2x3 rows[2];
    column_major float2x3 columns[2];
    row_major float2x3 nested[2][2];
}
float weigh(float2x3 m[2])
{
    float r = 0;
    for (int k = 0; k < 2; k++)
        for (int i = 0; i < 2; i++)
            for (int j = 0; j < 3; j++)
                r = r * 1.5 + m[k][i][j];
    return r;
}
float weighAny(float2x3 m[]) { return m[m.getCount() - 1][1][2]; }

// The elements of constant arrays are constants.
static const int Lengths[] = { 2, 3, 4 };
static const int Second = Lengths[1];
struct Limits { static const int most[2] = { 11, 12 }; }
int number<let N : int>() { return N; }
int constants(int which)
{
    const int own[] = { 5, 6, 7 };
    int sized[own[1]];
    switch (which)
    {
    case Lengths[0]: return number<own[2]>() * 100 + sized.getCount();
    case Second: return number<Limits.most[1]>();
    }
    return 0;
}

void main()
{
    int a[3] = { 1, 2, 3 };
    int b[2] = { 4, 5 };
    float2 v[2] = { float2(1, 2), float2(3, 4) };
    printf("%d %d %d\n", digits(a), digits(b), digits({ 7, 8, 9, 1 }));
    printf("%d %f\n", last(b), last(v).y);
    printf("%d %d %d\n", both(a, b), known(a, b), known<3>(a, b));
    raise(a, 2);
    printf("%d\n", digits(a));
    int c[2][3] = { { 1, 2, 3 }, { 4, 5, 6 } };
    printf("%d %d\n", rows(c), named(b));
    Sum s = { 3 };
    printf("%d\n", use(s));

    Matrices m;
    for (int k = 0; k < 2; k++)
        for (int i = 0; i < 2; i++)
            for (int j = 0; j < 3; j++)
            {
                float x = k * 6 + i * 3 + j;
                m.rows[k][i][j] = x;
                m.columns[k][i][j] = x;
                m.nested[0][k][i][j] = x;
                m.nested[1][k][i][j] = x * 2;
            }
    printf("%f %f %f\n", weigh(m.rows), weigh(m.columns), weighAny(m.rows));
    float2x3 plain[2] = m.rows;
    plain[0] = plain[1];
    plain = m.columns;
    float2x3 deep[2][2] = m.nested;
    printf("%f %f %f\n", weigh(plain), weigh(deep[0]), weigh(deep[1]));
    printf("%d %d %d\n", constants(2), constants(3), constants(4));
}
