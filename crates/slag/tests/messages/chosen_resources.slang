// targets: spirv hlsl
// Choices between resources that no target can follow.

Texture2D<float4> a, b, c;
RWStructuredBuffer<float4> colors;
uniform int k;

[shader("compute")]
[numthreads(1, 1, 1)]
void replaced()
{
    Texture2D<float4> list[2] = { a, b };
    list[k] = c;
    colors[0] = list[0].Load(int3(0, 0, 0));
}
