// The sets of extended instructions have numbers of their own.
RWStructuredBuffer<float> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    float x = 3;
    result[0] = spirv_asm
    {
        result:$$float = OpExtInst glsl450 3100
    };
    result[1] = spirv_asm
    {
        result:$$float = OpExtInst glsl450 0 $x $x
    };
    result[2] = spirv_asm
    {
        %set = OpExtInstImport "OpenCL.std";
        result:$$float = OpExtInst %set 3100 $x
    };
    // Nobody knows all instructions of a set without an effect.
    result[3] = spirv_asm
    {
        %set = OpExtInstImport "NonSemantic.Mine";
        %y:$$void = OpExtInst %set 3100 $x;
        result:$$float = OpExtInst glsl450 31 $x
    };
}
