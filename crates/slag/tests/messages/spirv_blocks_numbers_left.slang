// targets: spirv
// An operand for which no number has asked.
RWStructuredBuffer<uint> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void too_many()
{
    static const uint relaxed = 0;
    uint x = 3;
    result[0] = spirv_asm
    {
        %y:$$uint = OpCopyObject $x;
        OpDecorate %y !relaxed 4;
        result:$$uint = OpCopyObject %y
    };
}
