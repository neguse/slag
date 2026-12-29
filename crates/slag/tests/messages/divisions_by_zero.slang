// A zero only counts where the program gets.
#define SIZE 0
static const int STEP = 0;
RWStructuredBuffer<int> numbers;

int per<let N : int>(int x) { return N != 0 ? x / N : 0; }

[shader("compute")] [numthreads(1, 1, 1)]
void main()
{
    int x = numbers[0];
    numbers[1] = SIZE > 0 ? x % SIZE : x;
    numbers[2] = STEP != 0 && x % STEP == 1;
    if (SIZE != 0)
        numbers[3] = x / SIZE;
    int size = 0;
    while (size > 0)
        numbers[4] = x / size;
    numbers[5] = per<0>(x) + per<3>(x);

    numbers[6] = x / SIZE;
    numbers[7] = x % (2 * STEP);
    x /= size;
    numbers[8] = x;
    // Every part of a vector is calculated, whatever the others are.
    int2 v = int2(x, 1) / STEP;
    v %= int2(size);
    v /= int2(1, 0);
    numbers[9] = v.x + v.y;
}
