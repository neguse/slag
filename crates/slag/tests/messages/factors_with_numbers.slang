// targets: spirv hlsl
// A number behind the semantic would have to say which factor comes first, and no target can do that.
struct Point { float4 at : SV_Position; }
struct Factors
{
    float left : SV_TessFactor0;
    float rest[2] : SV_TessFactor1;
    float2 inside : SV_InsideTessFactor1;
}

Factors divide() { return { 1, { 2, 3 }, 4 }; }

[domain("quad")] [partitioning("integer")] [outputtopology("triangle_cw")]
[outputcontrolpoints(4)] [patchconstantfunc("divide")]
[shader("hull")]
Point control(InputPatch<Point, 4> given, uint i : SV_OutputControlPointID) { return given[i]; }

struct Given { float left : SV_TessFactor0; float right : SV_TessFactor2; }

[domain("quad")]
[shader("domain")]
Point place(Given given, float inside : SV_InsideTessFactor1, float2 at : SV_DomainLocation, const OutputPatch<Point, 4> p)
{
    return { p[0].at * (given.left + given.right) + inside + at.x };
}

// What has all factors of its domain begins with the first one, whatever its number says.
struct Whole { float edges[3] : SV_TessFactor1; float inside : SV_InsideTessFactor1; }

Whole whole() { return { { 1, 2, 3 }, 4 }; }

[domain("tri")] [partitioning("integer")] [outputtopology("triangle_cw")]
[outputcontrolpoints(3)] [patchconstantfunc("whole")]
[shader("hull")]
Point all(InputPatch<Point, 3> given, uint i : SV_OutputControlPointID) { return given[i]; }
