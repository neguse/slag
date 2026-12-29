// A division by zero is only a mistake where the program gets.
#define SIZE 0
static const int STEP = 0;
static const int COUNT = SIZE != 0 ? 8 / SIZE : 3;

int per<let N : int>(int x) { return N != 0 ? x / N : -1; }

int rest<let N : int>(int x)
{
    if (N == 0)
        return -2;
    return x % N;
}

int by(int x, int size) { return size != 0 ? x / size : -3; }

int chosen(int x)
{
    switch (STEP)
    {
    case 0: return 10;
    default: return x % STEP;
    }
}

struct Grid<let N : int>
{
    int cells[N > 0 ? 12 / N : 2];
}

void main()
{
    int x = 7;
    printf("%d %d\n", SIZE != 0 ? x % SIZE : 1, STEP == 0 ? 2 : x / STEP);
    printf("%d %d\n", int(STEP != 0 && x % STEP == 1), int(STEP == 0 || x % STEP == 1));
    printf("%d %d %d\n", per<0>(x), per<2>(x), rest<0>(x) + rest<4>(x));
    printf("%d %d %d %d\n", by(x, 0), by(x, 3), chosen(x), COUNT);

    Grid<0> none;
    Grid<4> some;
    printf("%d %d\n", none.cells.getCount(), some.cells.getCount());

    int size = 0;
    int sum = 0;
    while (sum < size)
        sum += x / size;
    if (size > 0)
        sum += x % size;
    printf("%d\n", sum);

    // The variable has another value by then.
    size = 2;
    int3 v = int3(x, 8, -9) / size;
    x /= size;
    printf("%d %d %d %d\n", v.x, v.y, v.z, x);
    // No part of these vectors is calculated either.
    int2 w = STEP != 0 ? int2(x, 1) / STEP : int2(4, 5);
    printf("%d %d\n", w.x, w.y);
}
