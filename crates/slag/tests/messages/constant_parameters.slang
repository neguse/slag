// What a function asks of its parameters with 'constexpr', and calls that do not fit.

RWStructuredBuffer<int> numbers;

int even(constexpr int count)
{
    static_assert(count % 2 == 0, "the count has to be even");
    return count / 2;
}
int large(int count)
{
    static_assert(count > 4, "too small");
    return count;
}
int through(int count)
{
    return even(count);
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    numbers[0] = even(4) + even(3);
    numbers[1] = even(numbers[2]);
    numbers[2] = through(4);
    numbers[3] = large(5);

    // The library asks for something, too.
    let few = CoopVec<int, 4>(1, 2, 3);
    numbers[4] = few[4];
}
