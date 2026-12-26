// targets: spirv glsl hlsl dxil
// Factors that are no single numbers of 32 bits are converted, and none of them gets lost.
struct Point { float4 at : SV_Position; }
struct Whole { int edges[4] : SV_TessFactor; int inside[2] : SV_InsideTessFactor; }
struct Exact { double edges[4] : SV_TessFactor; half2 inside : SV_InsideTessFactor; }
struct Nested { float edges[2][2] : SV_TessFactor; float1 inside[2] : SV_InsideTessFactor; }

StructuredBuffer<int> given;

Whole whole() { return { { given[0], 2, 3, 4 }, { 5, given[1] } }; }
Exact exact() { return { { given[0], 2, 3, 4 }, { 5, given[1] } }; }
Nested nested() { return { { { given[0], 2 }, { 3, 4 } }, { 5, given[1] } }; }

[domain("quad")] [partitioning("integer")] [outputtopology("triangle_cw")]
[outputcontrolpoints(4)] [patchconstantfunc("whole")]
[shader("hull")]
Point first(InputPatch<Point, 4> given, uint i : SV_OutputControlPointID) { return given[i]; }

[domain("quad")] [partitioning("integer")] [outputtopology("triangle_cw")]
[outputcontrolpoints(4)] [patchconstantfunc("exact")]
[shader("hull")]
Point second(InputPatch<Point, 4> given, uint i : SV_OutputControlPointID) { return given[i]; }

[domain("quad")] [partitioning("integer")] [outputtopology("triangle_cw")]
[outputcontrolpoints(4)] [patchconstantfunc("nested")]
[shader("hull")]
Point third(InputPatch<Point, 4> given, uint i : SV_OutputControlPointID) { return given[i]; }
