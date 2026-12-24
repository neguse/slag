// targets: spirv metal glsl
// Pointers to arrays without a length. A step over such an array goes to its next element.

uniform Ptr<int[]> numbers;
uniform Ptr<float3x4[2][]> pairs;
uniform Ptr<int[]>* deep;
RWStructuredBuffer<Ptr<int[]>> list;
RWStructuredBuffer<int> result;
groupshared Ptr<int[]> shared_pointer;

void put(Ptr<int[]> to, int i)
{
    (*to)[i] = 7;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void compute_main(uint3 id : SV_DispatchThreadID)
{
    result[0] = (*numbers)[id.y] + numbers[1][id.y];
    result[1] = int((*pairs)[id.x][1][2][3]);
    put(*deep, 2);
    put(list[1], 3);
    shared_pointer = id.x > 1 ? numbers : list[0];
    put(shared_pointer + id.y, 4);
}
