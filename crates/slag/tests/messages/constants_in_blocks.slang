// targets: spirv
RWStructuredBuffer<int> numbers;

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    static const int T = 3;
    static const int T = 4;
    { static const int T = 5; numbers[1] = T; }
    { numbers[0] = Later; static const int Later = 5; }
    { static const int Gone = 1; }
    numbers[0] = Gone;
}
