// targets: hlsl
[vk::constant_id(0)]
const int WIDTH = 8;

RWStructuredBuffer<int> result;

[shader("compute")]
[numthreads(WIDTH, 1, 1)]
void fill(uint3 id : SV_DispatchThreadID)
{
    result[id.x] = WIDTH;
}
