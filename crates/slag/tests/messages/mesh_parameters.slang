// What a mesh shader makes is said with words of HLSL in front of its parameters.

struct Corner { float4 position : SV_Position; }
struct Face { uint id : COLOR; }

[numthreads(1, 1, 1)]
[outputtopology("triangle")]
[shader("mesh")]
void mesh(
    out indices uint3 one,
    out vertices Corner corners[],
    in primitives Face faces[1]) {
    SetMeshOutputCounts(3, 1);
}
