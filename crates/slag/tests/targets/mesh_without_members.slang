// targets: spirv glsl hlsl dxil metal
// Vertices and primitives without members are only counted, and writing them does nothing.
struct Nothing { }
struct Corner { float4 position : SV_Position; }

[shader("mesh")]
[numthreads(1, 1, 1)]
[outputtopology("triangle")]
void build(
    out vertices Corner corners[3],
    out primitives Nothing more[1],
    out indices uint3 triangles[1])
{
    SetMeshOutputCounts(3, 1);
    triangles[0] = uint3(0, 1, 2);
    for (int k = 0; k < 3; k++)
    {
        Corner corner = { float4(k, k, 0, 1) };
        corners[k] = corner;
    }
    Nothing nothing = {};
    more[0] = nothing;
}
