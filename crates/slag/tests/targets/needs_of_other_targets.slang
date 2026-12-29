// A function or a type can say what its code needs in the files of one target. The others have nothing to do for it.

RWStructuredBuffer<float> sums;

__glsl_extension(GL_EXT_control_flow_attributes)
struct Pair
{
    float a;
    float b;
}

__glsl_extension(GL_KHR_shader_subgroup_basic)
__glsl_version(460)
__spirv_version(1.4)
__wgsl_extension(subgroups)
float sum_of(Pair p)
{
    return p.a + p.b;
}

[shader("compute")]
[numthreads(4, 1, 1)]
void main(uint3 at : SV_DispatchThreadID)
{
    Pair p = { float(at.x), 0.5f };
    sums[at.x] = sum_of(p);
}
