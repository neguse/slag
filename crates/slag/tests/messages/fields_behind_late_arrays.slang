// targets: spirv
// Only the host knows how long the first array is, and so where the second field starts.
[[vk::constant_id(0)]] const int length = 4;
struct Weights { float list[length]; }
struct Pair { Weights weights; float after; }
ConstantBuffer<Pair> pair;
RWStructuredBuffer<float> result;
[shader("compute")]
[numthreads(1, 1, 1)]
void main() { result[0] = pair.after; }
