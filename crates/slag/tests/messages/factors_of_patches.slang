// The factors of a patch are single numbers, so what holds them otherwise would lose some.
struct Point { float4 at : SV_Position; }
struct Pairs { float2 edges[2] : SV_TessFactor; float inside[2] : SV_InsideTessFactor; }
struct Turned { float2x2 edges : SV_TessFactor; float inside[2] : SV_InsideTessFactor; }
struct Names { float a; float b; float c; float d; }
struct Named { Names edges : SV_TessFactor; float inside[2] : SV_InsideTessFactor; }
struct Given { float1x4 edges : SV_TessFactor; float inside[2] : SV_InsideTessFactor; }

Pairs pairs() { return {}; }
Turned turned() { return {}; }
Named named() { return {}; }
void given(out Given a) { a = {}; }

[domain("quad")] [partitioning("integer")] [outputtopology("triangle_cw")]
[outputcontrolpoints(4)] [patchconstantfunc("pairs")]
[shader("hull")]
Point first(InputPatch<Point, 4> given, uint i : SV_OutputControlPointID) { return given[i]; }

[domain("quad")] [partitioning("integer")] [outputtopology("triangle_cw")]
[outputcontrolpoints(4)] [patchconstantfunc("turned")]
[shader("hull")]
Point second(InputPatch<Point, 4> given, uint i : SV_OutputControlPointID) { return given[i]; }

[domain("quad")] [partitioning("integer")] [outputtopology("triangle_cw")]
[outputcontrolpoints(4)] [patchconstantfunc("named")]
[shader("hull")]
Point third(InputPatch<Point, 4> given, uint i : SV_OutputControlPointID) { return given[i]; }

[domain("quad")] [partitioning("integer")] [outputtopology("triangle_cw")]
[outputcontrolpoints(4)] [patchconstantfunc("given")]
[shader("hull")]
Point fourth(InputPatch<Point, 4> given, uint i : SV_OutputControlPointID) { return given[i]; }
