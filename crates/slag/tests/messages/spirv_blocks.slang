// Mistakes in the instructions of SPIR-V that a program contains.
RWStructuredBuffer<uint> numbers;
struct Empty {}

uint typical(uint x, float y)
{
    uint a = spirv_asm { result:$$uint = OpIAddd $x $x };
    uint b = spirv_asm { result:$$uint = IAdd $x $x };
    uint c = spirv_asm { %sum:$$uint = OpIAdd $x $x };
    uint d = spirv_asm { result:$$uint = OpIAdd $x };
    uint e = spirv_asm { result:$$uint = OpIAdd $x $x $x };
    uint f = spirv_asm { result:$$uint = OpIAdd %x $x };
    uint g = spirv_asm { result = OpIAdd $x $x };
    uint h = spirv_asm { result:$$uint = OpIAdd 5 $x };
    uint i = spirv_asm { result:$$uint = OpAtomicIAdd &numbers[0] Devce None $x };
    uint j = spirv_asm { result:$$uint = OpCopyObject $x; OpNop };
    uint k = spirv_asm { result:$$uint = OpExtInst $x FindILsb $x };
    uint l = spirv_asm { %a:$$float = OpFAdd $y $y; result:$$uint = OpConvertFToU %a Relaxed };
    spirv_asm { %a = OpTypeInt 32 0; %a = OpTypeInt 32 0; };
    spirv_asm { OpCapability Shadr; OpExtension Name; OpMemoryBarrier Device 6; };
    spirv_asm { OpStore &x };
    spirv_asm { OpStore &(x + 1) $x };
    spirv_asm { %p = OpTypePointer Function $$uint; %q:$$uint = OpSpecConstantOp Add $x $x; };
    spirv_asm { %s = OpExtInstImport "GLSL.std.451"; };
    spirv_asm { %z:$$float = OpSpecConstantOp OpFAdd $y $y; };
    spirv_asm { OpBranch %s; };
    spirv_asm { %s = OpExtInstImport "NonSemantic.Notes"; %n = OpExtInstWithForwardRefsKHR $$void %s 1 $x; };
    spirv_asm { OpExecutionMode $x LocalSize 1 1 1 };
    spirv_asm { OpStore &x !x };
    return a + b + c + d + e + f + g + h + i + j + k + l;
}
