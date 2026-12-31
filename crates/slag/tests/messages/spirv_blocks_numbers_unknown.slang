// targets: spirv
// No newer SPIR-V will have more instructions in this set. What stands behind such a number says nothing.
RWStructuredBuffer<float> result;
static const uint NOTHING = 9999;

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    float x = 3;
    result[0] = spirv_asm
    {
        result:$$float = OpExtInst glsl450 !NOTHING
    };
    result[1] = spirv_asm
    {
        result:$$float = OpExtInst glsl450 !NOTHING $x
    };
}
