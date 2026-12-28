// targets: glsl hlsl-6.6
// Amplification shaders of other code call these functions. In GLSL all of them hand on the same variable.

struct Meshlet { float4 color; uint first; }
groupshared Meshlet meshlet;

export void starts(uint n, float4 color)
{
    meshlet.color = color;
    meshlet.first = n * 3;
    DispatchMesh(n, 1, 1, meshlet);
}
export void starts_red(uint n)
{
    Meshlet red = { float4(1, 0, 0, 1), n };
    meshlet = red;
    DispatchMesh(n, 2, 1, meshlet);
}
