// targets: metal
[vk::constant_id(0)]
const int COUNT = 4;

RWStructuredBuffer<float> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void fill(uint3 id : SV_DispatchThreadID)
{
    float all[COUNT];
    all[id.x] = 1;
    result[0] = all[id.y];
}
