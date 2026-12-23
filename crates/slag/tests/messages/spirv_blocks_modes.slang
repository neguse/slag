// What contradicts the entry point or the version of the module.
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

// The first instruction needs version 1.4, which has no longer what the second one says.
[shader("compute")] [numthreads(4, 1, 1)]
void late(uint x : SV_GroupIndex)
{
    spirv_asm { %copy:$$uint = OpCopyLogical $x };
    spirv_asm { %b = OpTypeStruct $$uint; OpDecorate %b BufferBlock };
}

[shader("fragment")]
float4 drawn(float4 at : SV_Position) : SV_Target
{
    spirv_asm { OpExecutionMode __entryPoint OriginLowerLeft; OpExecutionMode __entryPoint EarlyFragmentTests; };
    return at;
}
