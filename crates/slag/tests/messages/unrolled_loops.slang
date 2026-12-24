// targets: spirv
RWStructuredBuffer<int> numbers;

cbuffer Settings
{
    int count;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void run()
{
    int sum = 0;
    [ForceUnroll]
    for (int i = 0; i < count; i++)
        sum += numbers[i];

    // When the outer loop is right, the inner one is, too.
    [ForceUnroll]
    while (sum < count)
    {
        [ForceUnroll]
        for (int i = 0; i < count; i++)
            sum++;
    }

    [ForceUnroll]
    for (;;)
    {
        if (numbers[sum] == 0)
            break;
        sum++;
    }

    [ForceUnroll(3)]
    for (int i = 0; i < 4; i++)
        sum += i;

    [ForceUnroll(1)]
    do
    {
        sum++;
    } while (sum < 4);

    [ForceUnroll(-1)]
    for (int i = 0; i < 4; i++)
        sum += i;

    [ForceUnroll]
    for (int i = 0; i < 5000; i++)
        sum += i;

    // These end in time.
    [ForceUnroll(4)]
    for (int i = 0; i < 4; i++)
        sum += i;
    [ForceUnroll(0)]
    for (int i = 0; i < 4; i++)
        sum += i;
    numbers[0] = sum;
}
