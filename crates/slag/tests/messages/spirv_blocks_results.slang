// targets: spirv
RWStructuredBuffer<uint> output;

[shader("compute")] [numthreads(1, 1, 1)]
void writes(uint3 id : SV_DispatchThreadID)
{
    uint x = id.x;
    uint3 all = id;
    output[0] = spirv_asm { result:$$uint = OpIAdd $x $x; %y:$$uint = OpCopyObject %result; };
    spirv_asm { %a:$$uint = OpStore &output[0] $x; };
    spirv_asm { %a = OpNop; };
    spirv_asm { %a:$$uint = OpString "x"; };
    spirv_asm { OpNop $x; };
    spirv_asm { %m:$$uint = OpConstant 4294967296; };
    spirv_asm { OpMemoryBarrier $x | $x None; };
}
