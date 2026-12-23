// What shows only when the instructions of a program are written into a module.
RWStructuredBuffer<uint> numbers;
RWStructuredBuffer<bool> flags;
struct Fixed { uint amount; }
ConstantBuffer<Fixed> fixed;
groupshared uint shared;

[shader("compute")] [numthreads(4, 1, 1)]
void fill(uint3 id : SV_DispatchThreadID)
{
    uint x = id.x;
    float y = x;
    bool b = x > 1;
    spirv_asm { OpStore &numbers[0] $y };
    spirv_asm { OpStore &flags[0] $b };
    spirv_asm { OpStore $x $x };
    spirv_asm { %pair:$$uint2 = OpConstantComposite $x $x };
    spirv_asm { %old:$$uint = OpAtomicIAdd &shared $x None $x };
    spirv_asm { OpMemoryBarrier Device UniformMemory };
    spirv_asm { %q:$$uint = __truncate $$uint $y; };
    spirv_asm { OpCapability Kernel; };
    spirv_asm { %n:$$uint = OpGroupNonUniformIAdd Device Reduce $x; };
    spirv_asm { %a:$$uint = OpLoad &fixed.amount; OpStore &fixed.amount $x; };
    spirv_asm { %p = OpTypePipe ReadOnly };
}
