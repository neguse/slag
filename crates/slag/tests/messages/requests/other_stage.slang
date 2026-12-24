RWStructuredBuffer<int> output;

[shader("compute")] [numthreads(1, 1, 1)]
void fill() { output[0] = 1; }
