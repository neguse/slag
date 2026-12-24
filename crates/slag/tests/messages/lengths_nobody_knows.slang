// targets: spirv
int count(int numbers[]) { return numbers.getCount(); }

uniform int numbers[];
RWStructuredBuffer<int> output;

[shader("compute")] [numthreads(1, 1, 1)]
void counts() { output[0] = count(numbers); }
