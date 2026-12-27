RWStructuredBuffer<int> numbers_0 : register(u0);

typedef int Array_0[3L];

struct Pair_0
{
    int a_0;
    int b_0;
};

void change_0(inout int rows_0[2L][3L], int x_0)
{
    rows_0[x_0 & 1L][x_0 % 3L] = numbers_0[x_0 & 7L];
}

[noinline]
int one_0(int x_1)
{
    return int(uint(x_1) * uint(numbers_0[x_1 & 7L]));
}

[noinline]
Array_0 many_0(int x_2)
{
    int all_0[3L] = { x_2, numbers_0[int(0)], numbers_0[x_2 & 7L] };
    return all_0;
}

int table_0(int rows_1[2L][3L], int x_3)
{
    return int(uint(rows_1[x_3 & 1L][x_3 % 3L]) + uint(numbers_0[x_3 & 7L]));
}

int pair_0(Pair_0 p_0)
{
    return int(uint(p_0.a_0) + uint(numbers_0[p_0.b_0 & 7L]));
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id_0 : SV_DispatchThreadID)
{
    int x_4 = int(id_0.x);
    int rows_2[2L][3L];
    int i_0 = int(0);
    for(;;)
    {
        if(!(i_0 < 6L))
        {
            break;
        }
        rows_2[i_0 / 3L][i_0 % 3L] = numbers_0[i_0];
        i_0 = i_0 + 1L;
    }
    change_0(rows_2, x_4);
    Pair_0 p_1 = { x_4, int(id_0.y) };
    int _S1[3L] = many_0(x_4);
    numbers_0[x_4] = int(uint(one_0(x_4)) + uint(_S1[id_0.y % 3U]) + uint(table_0(rows_2, x_4)) + uint(pair_0(p_1)));
}
