// targets: spirv metal-3.2 hlsl-6.6
// A function with `[noinline]` stays apart from its callers where the next compiler can take that.
// DXC refuses such functions when they pass anything but numbers and lists of them.

struct Pair
{
    int a;
    int b;
};

RWStructuredBuffer<int> numbers;

[noinline]
int one(int x)
{
    return x * numbers[x & 7];
}

[noinline]
int[3] many(int x)
{
    int all[3] = { x, numbers[0], numbers[x & 7] };
    return all;
}

[noinline]
int table(int rows[2][3], int x)
{
    return rows[x & 1][x % 3] + numbers[x & 7];
}

[noinline]
void change(inout int rows[2][3], int x)
{
    rows[x & 1][x % 3] = numbers[x & 7];
}

[noinline]
int pair(Pair p)
{
    return p.a + numbers[p.b & 7];
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    int x = id.x;
    int rows[2][3];
    for (int i = 0; i < 6; i++)
        rows[i / 3][i % 3] = numbers[i];
    change(rows, x);
    Pair p = { x, id.y };
    numbers[x] = one(x) + many(x)[id.y % 3] + table(rows, x) + pair(p);
}
