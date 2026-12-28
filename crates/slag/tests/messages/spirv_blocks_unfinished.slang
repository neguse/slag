uint low(uint a, uint b)
{
    return spirv_asm
    {
        %pair = OpUMulExtended $a $b;
        %uint = ;
        : $$uint;
        result = OpIAdd $a -;
        OpNop : $$uint
    };
}
