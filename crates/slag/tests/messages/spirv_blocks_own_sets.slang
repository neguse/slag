// targets: spirv
// A constant can give the number of an instruction, and the set that the block imports says which numbers there are.
// Sets for tools grow, so every number is fine there. What they give is no value that the program could use.
RWStructuredBuffer<float> result;
static const uint NOTHING = 9999;

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    float x = 3;
    result[0] = spirv_asm
    {
        %notes = OpExtInstImport "NonSemantic.Notes";
        %math = OpExtInstImport "GLSL.std.450";
        %note:$$void = OpExtInst %notes !NOTHING $x;
        result:$$float = OpExtInst %math !NOTHING $x
    };
    result[1] = spirv_asm
    {
        %math = OpExtInstImport "GLSL.std.450";
        result:$$float = OpExtInst %math !26 $x
    };
    result[2] = spirv_asm
    {
        %notes = OpExtInstImport "NonSemantic.Notes";
        %note:$$float = OpExtInst %notes 7 $x;
        result:$$float = OpFAdd %note $x
    };
    float noted = spirv_asm
    {
        %notes = OpExtInstImport "NonSemantic.Notes";
        result:$$float = OpExtInst %notes 7 $x
    };
    result[3] = noted + x;
    Texture2D<float4> image = spirv_asm
    {
        %notes = OpExtInstImport "NonSemantic.Notes";
        result:$$Texture2D<float4> = OpExtInst %notes 7 $x
    };
    result[4] = image[uint2(0, 0)].x;
    float* far = spirv_asm
    {
        %notes = OpExtInstImport "NonSemantic.Notes";
        result:$$float* = OpExtInst %notes 7 $x
    };
    result[5] = *far;
}
