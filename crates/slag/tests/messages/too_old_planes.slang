// targets: hlsl-5.1
// Before shader model 6.0 each kind of distance has only two registers.
struct Vertex
{
    float4 place : SV_Position;
    float planes[3] : SV_ClipDistance;
};

[shader("vertex")]
Vertex vertices(float4 place : PLACE)
{
    return { place, { 1, 2, 3 } };
}
