RWStructuredBuffer<int> result;

struct Pointers
{
    int* numbers;
}

ConstantBuffer<Pointers> pointers;

[shader("compute")]
[numthreads(1, 1, 1)]
void add(uint3 id : SV_DispatchThreadID)
{
    int* place = pointers.numbers;
    if (id.x != 0)
        place = __getAddress(result[id.x]);
    *place = 1;
}
