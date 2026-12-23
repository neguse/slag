// Execution modes that contradict the entry point whose code asks for them.
RWStructuredBuffer<uint> numbers;

[shader("compute")] [numthreads(4, 1, 1)]
void sized()
{
    spirv_asm { OpExecutionMode __entryPoint LocalSize 8 1 1 };
    numbers[0] = 1;
}

[shader("compute")] [numthreads(4, 1, 1)]
void placed()
{
    spirv_asm { OpExecutionMode __entryPoint LocalSize 4 1 1; OpExecutionMode __entryPoint OriginLowerLeft; };
    numbers[0] = 1;
}

[shader("fragment")]
float4 drawn(float4 at : SV_Position) : SV_Target
{
    spirv_asm { OpExecutionMode __entryPoint OriginLowerLeft; OpExecutionMode __entryPoint EarlyFragmentTests; };
    return at;
}
