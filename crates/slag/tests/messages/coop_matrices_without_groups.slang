// targets: spirv
// A matrix of a workgroup needs one. One of a subgroup is there in every stage.
using namespace linalg;
typealias Wide<let scope : MemoryScope> = CoopMat<float, scope, 4, 16, CoopMatMatrixUse.MatrixAccumulator>;
RWStructuredBuffer<float> result;

[shader("fragment")]
float4 of_a_workgroup(float4 place : SV_Position) : SV_Target
{
    let m = Wide<MemoryScope.Workgroup>(place.x);
    return (m + m)[1];
}

[shader("fragment")]
float4 of_a_subgroup(float4 place : SV_Position) : SV_Target
{
    let m = Wide<MemoryScope.Subgroup>(place.x);
    return (m + m)[1];
}
