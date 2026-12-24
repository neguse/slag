// Calculations that every target answers in another way.
RWStructuredBuffer<int> numbers;
static const int SHIFTED = 1 << 40;
int shifted<let N : int>() { return 1 << N; }
int divided<let N : int>() { return 10 / N; }
int kept<let N : int>() { static const int value = 5 << N; return value; }

[shader("compute")] [numthreads(1, 1, 1)]
void main()
{
    int amount = 33;
    numbers[0] = 7 << 39;
    numbers[1] = numbers[0] << amount;
    numbers[2] = numbers[0] >> -1;
    numbers[3] = shifted<34>() + shifted<3>();
    numbers[4] = divided<0>();
    numbers[5] = kept<35>();
    numbers[6] = int8_t(-128) / int8_t(-1);
    numbers[7] = operator<<(1, 36);
    numbers[8] = SHIFTED;
}
