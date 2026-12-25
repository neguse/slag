// targets: spirv hlsl
RWStructuredBuffer<double> numbers;

[shader("compute")] [numthreads(1, 1, 1)]
void functions()
{
    double x = numbers[0];
    numbers[1] = pow(x, 2.5L) + sin(x);
    // Everything else is there for numbers of 64 bits.
    numbers[2] = sqrt(floor(x)) + exp2(x);
}
