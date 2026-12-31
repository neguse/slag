// The last part of a `for` runs between two rounds, and SPIR-V wants every way through it to lead to the next one.
// A place that nothing reaches is no way out of it, although the function that is called there leaves one behind.
RWStructuredBuffer<int> numbers;

[ForceInline]
int step(int i)
{
    if (i == 3)
    {
        if (numbers[0] == 5)
        {
            if (numbers[1] == 6)
                return 1;
            numbers[2] = 1;
        }
        else
        {
            numbers[3] = 2;
        }
        numbers[4] = i;
        return i;
    }
    return 4;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    for (int i = 0; i < 10; i += step(i))
        numbers[5] += i;
}
