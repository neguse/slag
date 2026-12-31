// targets: spirv hlsl metal
// A text in a 'static' variable is known only when the shader runs, even if nothing reads it.
RWStructuredBuffer<uint> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    String name = "a";
    static const String kept = name;
    result[0] = 1;
}
