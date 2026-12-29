// A program with a list of any length can choose the last element where there is one, and the code for the others never runs.
static const int NONE = 0;
static const int FAR = 9;

struct Lights<let N : int>
{
    int all[N];
    int3 color;

    int last() { return N > 0 ? all[N - 1] : -1; }
    int first()
    {
        if (N == 0)
            return -2;
        return all[0];
    }
    int sum()
    {
        int sum = 100;
        for (int i = 0; i < N; i++)
            sum += i == 0 ? all[0] : all[i] - all[i - 1];
        return sum;
    }
    [mutating]
    void set(int x)
    {
        for (int i = 0; i < N; i++)
        {
            all[0] = x;
            all[N - 1] += 1;
        }
    }
}

int component<let N : int>(vector<int, N> v) { return N > 2 ? v[2] : N > 1 ? v[1] : 0; }

int row(int2x3 m, int k)
{
    int r = 0;
    [ForceUnroll]
    for (int i = 0; i < 4; i++)
        r = r * 10 + (i < 2 ? m[i][k] : 9);
    return r;
}

groupshared int shared_list[2];

[noinline] int hidden(int x) { return x; }

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    int i = hidden(1);
    Lights<0> none = {};
    Lights<1> one = { { 5 }, int3(1, 2, 3) };
    Lights<3> three = { { 7, 11, 13 }, int3(4, 5, 6) };
    printf("%d %d %d\n", none.last(), one.last(), three.last());
    printf("%d %d %d\n", none.first(), one.first(), three.first());
    printf("%d %d %d\n", none.sum(), one.sum(), three.sum());
    none.set(40);
    one.set(50);
    three.set(60);
    printf("%d %d %d\n", none.color.y + none.all.getCount(), one.all[0], three.all[2]);
    printf("%d %d %d\n", component(int2(i, 21)), component(int3(i, 31, 32)), component(int4(41)));
    printf("%d\n", row(int2x3(i, 2, 3, 4, 5, 6), i));

    int list[4] = { i, 2, 3, 4 };
    int a = FAR < 4 ? list[FAR] : 14;
    if (FAR < 4)
        list[FAR] = 99;
    else
        list[i] = 15;
    printf("%d %d\n", a, list[1]);
    if (FAR < 2)
        shared_list[FAR] = 1;
    int k = FAR;
    printf("%d %d\n", k < 4 ? list[k] : 16, select(FAR < 4, list[FAR], 17));
    int rounds = 0;
    for (int j = 0; j < NONE; j++)
        rounds += list[NONE - 1];
    while (NONE > 0)
        rounds += list[FAR];
    // What is chosen here is not needed.
    int spare = list[FAR];
    printf("%d %d\n", rounds, NONE > 0 ? spare : 18);
}
