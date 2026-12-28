// What only the function of a shader itself can do in Metal.

struct Vertex { float4 at : SV_Position; }
struct Payload { float4 color; }
groupshared Payload payload;
export void sized(OutputVertices<Vertex, 3> corners) { SetMeshOutputCounts(3, 1); }
export void starts(uint n) { DispatchMesh(n, 1, 1, payload); }

// Each of these two needs has a stage, but not the same.
groupshared int sum;
export float both(float x)
{
    sum += 1;
    return ddx(x);
}

// The order of the pixels is up to the shader that calls this.
RasterizerOrderedTexture2D<float4> ordered;
export float4 adds(uint2 at) { ordered[at] += 1; return ordered[at]; }
export float4 adds_to(RasterizerOrderedTexture2D<float4> to, uint2 at) { to[at] += 1; return to[at]; }
