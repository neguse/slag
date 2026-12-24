// An assertion about the number of a round is known only when the loop is written out.
RWStructuredBuffer<int> numbers;

[shader("compute")] [numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    [ForceUnroll] for (int i = 0; i < 3; i++) { static_assert(i < 3, "fine"); numbers[i] = i; }
    [ForceUnroll] for (int j = 0; j < id.x; j++) { static_assert(j < 3, "nobody knows"); numbers[j] = j; }
}
