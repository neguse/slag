// targets: spirv glsl hlsl dxil
// The planes that cut a primitive and those that leave it out share the room of a vertex.

struct Clipped
{
    float4 place : SV_Position;
    float cut[5] : SV_ClipDistance;
    float left_out[4] : SV_CullDistance;
};
struct Filled
{
    float4 place : SV_Position;
    float cut[5] : SV_ClipDistance;
    float left_out[3] : SV_CullDistance;
};

[shader("vertex")]
Clipped clip(float4 at : AT)
{
    return { at, { 1, 2, 3, 4, 5 }, { 6, 7, 8, 9 } };
}

[shader("vertex")]
Filled fill(float4 at : AT)
{
    return { at, { 1, 2, 3, 4, 5 }, { 6, 7, 8 } };
}
