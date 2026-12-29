// targets: spirv glsl hlsl
struct Corner { float4 at : SV_Position; }
struct Edges { float edges[3] : SV_TessFactor; float inside : SV_InsideTessFactor; }
Edges divide(InputPatch<Corner, 3> patch)
{
    Edges e;
    e.edges = { 1, 1, 1 };
    e.inside = 1;
    return e;
}
[shader("hull")]
[domain("tri")]
[partitioning("integer")]
[outputtopology("triangle_cw")]
[patchconstantfunc("divide")]
Corner hull(InputPatch<Corner, 3> patch, uint i : SV_OutputControlPointID) { return patch[i]; }
