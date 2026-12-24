// targets: wgsl hlsl spirv
// Some languages refuse a calculation without a value, and others leave it to the driver.
RWStructuredBuffer<int> numbers;
int smallest() { return int.minValue; }

[shader("compute")] [numthreads(1, 1, 1)]
void calculate()
{
    int zero = 0;
    numbers[0] = 1 << 33;
    numbers[1] = numbers[0] << 40;
    numbers[2] = smallest() / -1;
}
