Buffer<float> given;
RWBuffer<float> results;

[shader("compute")]
[numthreads(1, 1, 1)]
void fill(uint3 id : SV_DispatchThreadID) { results[id.x] = given[id.x]; }
