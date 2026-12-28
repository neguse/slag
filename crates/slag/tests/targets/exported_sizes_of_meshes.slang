// targets: glsl hlsl-6.6
// A mesh shader of other code calls this function.

export void sizes(uint n) { SetMeshOutputCounts(n * 3, n); }
