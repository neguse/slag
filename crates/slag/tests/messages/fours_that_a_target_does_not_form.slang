// targets: hlsl dxil metal wgsl
RWStructuredBuffer<float> o;
[shader("compute")]
[numthreads(4, 4, 1)]
[DerivativeGroupLinear]
void rows(uint i : SV_GroupIndex)
{
    o[i] = QuadReadAcrossY(float(i));
}
[shader("compute")]
[numthreads(4, 4, 1)]
[DerivativeGroupQuad]
void quads(uint i : SV_GroupIndex)
{
    o[i] = QuadReadAcrossY(float(i));
}
[shader("compute")]
[numthreads(4, 4, 1)]
void either(uint i : SV_GroupIndex)
{
    o[i] = QuadReadAcrossY(float(i));
}
