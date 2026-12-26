// targets: metal-2.4 hlsl-6.2 dxil-6.2 glsl-4.50
// A stage that only later versions know is one mistake, whatever its code does.
struct Payload
{
    float depth;
}

[shader("miss")]
void sky(inout Payload payload)
{
    payload.depth = 1;
}

struct Corner
{
    float4 position : SV_Position;
}

[shader("mesh")]
[numthreads(1, 1, 1)]
[outputtopology("triangle")]
void build(out vertices Corner corners[3], out indices uint3 triangles[1])
{
}
