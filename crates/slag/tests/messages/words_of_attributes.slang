// What the arguments of attributes have to be.
struct Vertex { float4 place : SV_Position; }
struct Tess { float edges[3] : SV_TessFactor; float inside : SV_InsideTessFactor; }
static const int COUNT = 3;
Tess tess(InputPatch<Vertex, 3> patch) { return {}; }

[shader(COUNT)] void a() { }
[deprecated(COUNT)] void b() { }
[maxtessfactor(COUNT)] void c() { }
[maxvertexcount(1.5)] void d() { }
[maxvertexcount("3")] void e() { }
[outputcontrolpoints(-3)] void f() { }
[instance(MISSING)] void g() { }
[WaveSize(3)] [numthreads(1, 1, 1)] void h() { }

[shader("hull")] [domain("tri")] [partitioning("integer")] [outputtopology("triangle_cw")] [outputcontrolpoints(3)]
[patchconstantfunc("missing")]
Vertex i(InputPatch<Vertex, 3> patch, uint n : SV_OutputControlPointID) { return patch[n]; }

[shader("hull")] [domain("tri")] [partitioning("integer")] [outputtopology("triangle_cw")] [outputcontrolpoints(COUNT)]
[patchconstantfunc("Vertex")]
Vertex j(InputPatch<Vertex, 3> patch, uint n : SV_OutputControlPointID) { return patch[n]; }

Tess twice(InputPatch<Vertex, 3> patch) { return {}; }
Tess twice(OutputPatch<Vertex, 3> patch) { return {}; }
[shader("hull")] [domain("tri")] [partitioning("integer")] [outputtopology("triangle_cw")] [outputcontrolpoints(3)]
[patchconstantfunc("twice")]
Vertex l(InputPatch<Vertex, 3> patch, uint n : SV_OutputControlPointID) { return patch[n]; }

[shader("hull")] [domain("tri")] [partitioning("integer")] [outputtopology("triangle_cw")] [outputcontrolpoints(3)]
[patchconstantfunc("tes")]
Vertex m(InputPatch<Vertex, 3> patch, uint n : SV_OutputControlPointID) { return patch[n]; }

[shader("hull")] [domain("tri")] [partitioning("integer")] [outputtopology("triangle_cw")] [outputcontrolpoints(3)]
[patchconstantfunc("tess")]
Vertex k(InputPatch<Vertex, 3> patch, uint n : SV_OutputControlPointID) { return patch[n]; }
