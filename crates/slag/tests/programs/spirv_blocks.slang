// The instructions of blocks that a CPU can run too. Each line prints what the same calculation gives in the language itself.

struct Pair
{
    int first;
    float3 second;
}

groupshared uint counter;

float extended(float x, float y)
{
    return spirv_asm
    {
        %set = OpExtInstImport "GLSL.std.450";
        %larger:$$float = OpExtInst glsl450 FMax $x $y;
        result:$$float = OpExtInst %set Sqrt %larger
    };
}

T twice<T : __BuiltinArithmeticType>(T x)
{
    return spirv_asm { result:$$T = OpIAdd $x $x };
}

int remainder(int a, int b, bool ofFirst)
{
    if (ofFirst)
        return spirv_asm { result:$$int = OpSRem $a $b };
    return spirv_asm { result:$$int = OpSMod $a $b };
}

float remainder(float a, float b)
{
    return spirv_asm { result:$$float = OpFMod $a $b };
}

bool compare(float a, float b)
{
    return spirv_asm { %less:$$bool = OpFUnordLessThan $a $b; result:$$bool = OpCopyObject %less };
}

void numbers()
{
    float zero = 0;
    float nan = zero / zero;
    printf("%f %d %u\n", extended(9, 4), twice(-21), twice(0x80000001u));
    printf("%d %d %d %d\n", remainder(-7, 3, true), remainder(-7, 3, false), remainder(7, -3, false), remainder(6, -3, false));
    printf("%f %f\n", remainder(-7.5, 2), remainder(7.5, -2));
    printf("%d %d %d\n", int(compare(1, 2)), int(compare(2, 1)), int(compare(nan, 1)));

    int negative = -16;
    uint by = 2;
    printf("%d %u %d\n",
        spirv_asm { result:$$int = OpShiftRightArithmetic $negative $by },
        spirv_asm { %r:$$uint = OpShiftRightLogical $negative $by; result:$$uint = OpCopyObject %r },
        spirv_asm { result:$$int = OpBitFieldSExtract $negative $(4) $(3) });
    printf("%d %d %d\n",
        spirv_asm { result:$$int = OpExtInst glsl450 FindSMsb $negative },
        spirv_asm { result:$$int = OpExtInst glsl450 FindILsb $negative },
        spirv_asm { result:$$int = OpBitCount $negative });

    float third = -2.75;
    printf("%d %u %f\n",
        spirv_asm { result:$$int = OpConvertFToS $third },
        spirv_asm { result:$$uint = OpBitcast $third },
        spirv_asm { %half:$$half = OpFConvert $third; result:$$float = OpFConvert %half });
}

void types()
{
    float3 v = { 1, 2, 3 };
    float3 w = spirv_asm
    {
        %float = OpTypeFloat 32;
        %float3 = OpTypeVector %float 3;
        %two:%float = OpConstant !2.0f;
        %scaled:%float3 = OpVectorTimesScalar $v %two;
        %last:%float = OpCompositeExtract %scaled 2;
        result:$$float3 = OpCompositeInsert %last %scaled 0
    };
    printf("%f %f %f\n", w.x, w.y, w.z);
    float4 mixed = spirv_asm { result:$$float4 = OpVectorShuffle $v $w 0 5 1 3 };
    printf("%f %f %f %f\n", mixed.x, mixed.y, mixed.z, mixed.w);

    float2x3 m = { 1, 2, 3, 4, 5, 6 };
    float2 left = { 10, 1 };
    float3 product = spirv_asm { result:$$float3 = OpMatrixTimesVector $m $left };
    float3 same = mul(left, m);
    printf("%f %f %f, %f %f %f\n", product.x, product.y, product.z, same.x, same.y, same.z);
    float3x2 turned = spirv_asm { result:$$float3x2 = OpTranspose $m };
    printf("%f %f\n", turned[2].x, turned[2].y);

    Pair p = { 5, { 6, 7, 8 } };
    Pair q = spirv_asm { %f:$$float = OpConvertSToF $(p.first); result:$$Pair = OpCompositeInsert %f $p 1 2 };
    printf("%d %f %f %f\n", q.first, q.second.x, q.second.y, q.second.z);
}

void memory()
{
    int numbers[3] = { 1, 2, 3 };
    Pair p = { 5, { 6, 7, 8 } };
    int at = 1;
    float half = 0.5;
    spirv_asm
    {
        OpStore &numbers[at] $(20);
        %float = OpTypeFloat 32;
        %place = OpTypePointer Function %float;
        %y:%place = OpAccessChain &p $(1) $(1);
        OpStore %y $half
    };
    int sum = spirv_asm
    {
        %pointer = OpTypePointer Function $$int;
        %own:%pointer = OpVariable Function;
        %a:$$int = OpLoad &numbers[1];
        %b:$$int = OpLoad &p.first;
        %sum:$$int = OpIAdd %a %b;
        OpStore %own %sum;
        result:$$int = OpLoad %own
    };
    printf("%d %d %f %d\n", numbers[0], numbers[1], p.second.y, sum);

    counter = 40;
    uint before = spirv_asm { result:$$uint = OpAtomicIAdd &counter Workgroup None $(2u) };
    uint swapped = spirv_asm { result:$$uint = OpAtomicCompareExchange &counter Workgroup None None $(7u) $(42u) };
    spirv_asm { OpControlBarrier Workgroup Workgroup AcquireRelease | WorkgroupMemory };
    printf("%u %u %u\n", before, swapped, counter);
}

void repeated()
{
    int sum = 0;
    for (int i = 0; i < 4; i++)
    {
        if (i == 2)
            continue;
        sum = spirv_asm { %twice:$$int = OpIMul $i $(2); result:$$int = OpIAdd $sum %twice };
    }
    uint3 id = spirv_asm { result:$$uint3 = OpLoad builtin(GlobalInvocationId:uint3) };
    spirv_asm { %text = OpString "sum %d in thread %u\n"; %r:$$void = OpExtInst debugPrintf 1 %text $sum $(id.x) };
}

void main()
{
    numbers();
    types();
    memory();
    repeated();
}
