// targets: hlsl dxil spirv metal
// Direct3D wants a payload of the same size on both sides. The others need none.
struct Nothing {}
struct Inside
{
    Nothing all[4];
    float4 none[0];
}
groupshared Nothing nothing;
groupshared Inside inside;

[shader("amplification")]
[numthreads(1, 1, 1)]
void start()
{
    DispatchMesh(1, 1, 1, nothing);
}

[shader("amplification")]
[numthreads(1, 1, 1)]
void start_more()
{
    DispatchMesh(1, 1, 1, inside);
}
