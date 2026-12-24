// Assertions are looked at when the functions are put together, so they can use what every call gives.
RWStructuredBuffer<int> numbers;
[SpecializationConstant] const int COUNT = 4;
[ForceInline] int checked(int count) { static_assert(count % 2 == 0, "the count has to be even"); return count; }
int from_call(int count) { static_assert(count > 4, "too small"); return count; }

[shader("compute")] [numthreads(1, 1, 1)]
void main()
{
    int three = 3;
    int four = three + 1;
    numbers[0] = checked(four) + checked(three);
    numbers[1] = from_call(5);
    static_assert(numbers[0] == 1, "only the shader knows");
    static_assert(COUNT > 2, "only the host knows");
}
