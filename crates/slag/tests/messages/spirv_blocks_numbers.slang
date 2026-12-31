// targets: spirv
// Only the value of a constant behind '!' says which operands an instruction still needs.
RWStructuredBuffer<uint> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void enough()
{
    static const uint spec_id = 1;
    uint x = 3;
    result[0] = spirv_asm
    {
        %n:$$uint = OpSpecConstant 7;
        OpDecorate %n !spec_id 5;
        result:$$uint = OpIAdd $x %n
    };
}

[shader("compute")]
[numthreads(1, 1, 1)]
void too_few()
{
    static const uint spec_id = 1;
    static const uint two_dimensions = 1;
    uint x = 3;
    result[0] = spirv_asm
    {
        %n:$$uint = OpSpecConstant 7;
        OpDecorate %n !spec_id;
        result:$$uint = OpIAdd $x %n
    };
    result[1] = spirv_asm
    {
        %t = OpTypeImage $$float !two_dimensions;
        result:$$uint = OpCopyObject $x
    };
}
