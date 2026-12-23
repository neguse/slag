// What stages exchange piece by piece: the vertices of a patch, and the vertices and primitives that a stage makes.

#define PATCH_ELEMENT __subscript<TIndex : __BuiltinIntegerType>(TIndex index) -> T { [__op("elem")] get; }

[__magic("patch input")]
[require(glsl_hlsl_spirv, geometry)] [require(glsl_hlsl_spirv, hull)]
struct InputPatch<T, let N : int> { PATCH_ELEMENT }

[__magic("patch output")]
[require(glsl_hlsl_spirv, domain_hull)]
struct OutputPatch<T, let N : int> { PATCH_ELEMENT }

#define STREAM(NAME, WHAT) \
    [__magic(WHAT)] [require(glsl_hlsl_spirv, geometry)] \
    struct NAME<T> \
    { \
        [__op("emit_vertex")] void Append(T value); \
        [__op("end_strip")] void RestartStrip(); \
    }

STREAM(PointStream, "outlet points")
STREAM(LineStream, "outlet lines")
STREAM(TriangleStream, "outlet triangles")

[__op("outlet_set")] void __outletSet<O, T>(O outlet, uint index, T value);

#define NEEDS [require(glsl_hlsl_metal_spirv, meshshading)]
// Metal takes a vertex or a primitive as a whole, so it has no address there.
#define PARTS(NAME, LENGTH, WHAT, ADDRESS) \
    [__magic(WHAT)] [__NonCopyableType] \
    struct NAME<T, let LENGTH : uint> \
    { \
        __subscript(uint index) -> T \
        { \
            [mutating] NEEDS set { __outletSet(this, index, newValue); } \
            [require(ADDRESS, meshshading)] [__op("outlet_ptr")] ref; \
        } \
    }

PARTS(OutputVertices, MAX_VERTS, "outlet vertices", glsl_hlsl_spirv)
PARTS(OutputIndices, MAX_PRIMITIVES, "outlet indices", glsl_hlsl_metal_spirv)
PARTS(OutputPrimitives, MAX_PRIMITIVES, "outlet primitives", glsl_hlsl_spirv)

NEEDS [__op("mesh_counts")] void SetMeshOutputCounts(uint vertexCount, uint primitiveCount);
NEEDS [__op("dispatch_mesh")] void DispatchMesh<P>(uint threadGroupCountX, uint threadGroupCountY, uint threadGroupCountZ, __ref P meshPayload);
#undef NEEDS

#define QUAD(NAME, SCALE, OP) \
    [require(hlsl, sm_5_0)] [__op(OP)] \
    void NAME(float4 RawEdgeFactors, SCALE InsideScale, out float4 RoundedEdgeTessFactors, out float2 RoundedInsideTessFactors, out float2 UnroundedInsideTessFactors);
#define TRIANGLE(NAME, OP) \
    [require(hlsl, sm_5_0)] [__op(OP)] \
    void NAME(float3 RawEdgeFactors, float InsideScale, out float3 RoundedEdgeTessFactors, out float RoundedInsideTessFactor, out float UnroundedInsideTessFactor);

QUAD(Process2DQuadTessFactorsAvg, float2, "tess_factors.Process2DQuadTessFactorsAvg")
QUAD(Process2DQuadTessFactorsMax, float2, "tess_factors.Process2DQuadTessFactorsMax")
QUAD(Process2DQuadTessFactorsMin, float2, "tess_factors.Process2DQuadTessFactorsMin")
QUAD(ProcessQuadTessFactorsAvg, float, "tess_factors.ProcessQuadTessFactorsAvg")
QUAD(ProcessQuadTessFactorsMax, float, "tess_factors.ProcessQuadTessFactorsMax")
QUAD(ProcessQuadTessFactorsMin, float, "tess_factors.ProcessQuadTessFactorsMin")
TRIANGLE(ProcessTriTessFactorsAvg, "tess_factors.ProcessTriTessFactorsAvg")
TRIANGLE(ProcessTriTessFactorsMax, "tess_factors.ProcessTriTessFactorsMax")
TRIANGLE(ProcessTriTessFactorsMin, "tess_factors.ProcessTriTessFactorsMin")

[require(hlsl, sm_5_0)] [__op("tess_factors.ProcessIsolineTessFactors")]
void ProcessIsolineTessFactors(float RawDetailFactor, float RawDensityFactor, out float RoundedDetailFactor, out float RoundedDensityFactor);
