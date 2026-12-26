// targets: spirv glsl wgsl
// Each device has room for eight distances to planes, and only some have more.

struct Clipped
{
    float4 place : SV_Position;
    float near[6] : SV_ClipDistance0;
    float far[3] : SV_ClipDistance6;
};

[shader("vertex")]
Clipped clip(float4 at : AT)
{
    return { at, { 1, 2, 3, 4, 5, 6 }, { 7, 8, 9 } };
}
