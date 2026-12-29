// In this layout the last element of an array is not filled up, and the arrays of GLSL always are.
cbuffer Lights { float3 colors[2]; float power; };
RWStructuredBuffer<float3> lit;

[shader("compute")]
[numthreads(2, 1, 1)]
void fill(uint i : SV_DispatchThreadID)
{
    lit[i] = colors[i] * power;
}
