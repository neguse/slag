// What an assertion says about generic arguments is known when the generic function gets them.
RWStructuredBuffer<int> numbers;
int sized<T>() { static_assert(sizeof(T) == 4, "only types of 4 bytes"); return 1; }
int even<let N : int>() { static_assert(N % 2 == 0, "only even numbers"); return N; }

[shader("compute")] [numthreads(1, 1, 1)]
void main()
{
    numbers[0] = sized<int>() + sized<double>();
    numbers[1] = even<4>() + even<5>();

    // The library asks for something, too.
    let few = CoopVec<int, 4>(1, 2, 3);
    numbers[2] = few[4];
}
