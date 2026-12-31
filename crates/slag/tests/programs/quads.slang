// Every thread reads from the next one of its quad.
// Some targets take only constants for the number of that thread.
[shader("compute")]
[numthreads(4, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    uint lane = (id.x + 1) & 3;
    printf("%d\n", QuadReadLaneAt(int(id.x) * 10 + 5, lane));
}
