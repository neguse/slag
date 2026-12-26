// targets: spirv metal glsl hlsl-6.9 dxil-6.9 wgsl
// A cooperative vector among the data that the host gives, and one number of it that is chosen when the shader runs.
uniform CoopVec<float, 4> weights;
RWStructuredBuffer<float> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void compute(uint3 id : SV_DispatchThreadID)
{
    result[0] = weights[id.x] + weights[2];
}
