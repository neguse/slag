RWStructuredBuffer<float> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void fill() { result[0] = 1; }
