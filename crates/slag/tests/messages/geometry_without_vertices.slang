// targets: hlsl
// The validator of Direct3D wants every system value to be written, and nothing writes here.
struct Corner
{
    float4 place : SV_Position;
};

[shader("geometry")]
[maxvertexcount(3)]
void run(triangle Corner corners[3], inout TriangleStream<Corner> made)
{
    if (corners[0].place.w > 0)
        made.RestartStrip();
}
