// The values that these constants have by default need each other.

[[vk::constant_id(0)]] const int first = second + 1;
[[vk::constant_id(1)]] const int second = first + 1;

RWStructuredBuffer<int> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    result[0] = first;
}
