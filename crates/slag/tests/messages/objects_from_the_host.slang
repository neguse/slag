// targets: spirv
// A parameter exists even if nothing uses it.
class Counter { int value; }
struct Held { Counter counter; }
Held held;
RWStructuredBuffer<int> output;

[shader("compute")] [numthreads(1, 1, 1)]
void writes() { output[0] = 1; }
