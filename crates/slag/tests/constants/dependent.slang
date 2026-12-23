// The value that a constant has by default can follow from others.

bool is_large(int n) { return n > 16; }

[[vk::constant_id(0)]] const int count = 4;
[[vk::constant_id(1)]] const bool has_many = is_large(count) || count == 7;
[[vk::constant_id(2)]] const uint size = has_many ? 64u : uint(count) * 4;

RWStructuredBuffer<uint> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void compute_main()
{
    result[0] = size;
}
