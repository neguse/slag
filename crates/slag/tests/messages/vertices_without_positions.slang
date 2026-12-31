// targets: hlsl metal
// Direct3D takes such a mesh and draws nothing with it. The compiler of Metal refuses it.
struct Colored { float4 color : COLOR; }

[shader("mesh")]
[numthreads(1, 1, 1)]
[outputtopology("triangle")]
void build(out vertices Colored corners[3], out indices uint3 triangles[1])
{
    SetMeshOutputCounts(3, 1);
    triangles[0] = uint3(0, 1, 2);
    Colored corner = { 1 };
    corners[0] = corner;
}
