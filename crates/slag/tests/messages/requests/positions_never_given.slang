struct Vertex
{
    float4 place : POSITION;
    float3 color : COLOR;
}

[shader("vertex")]
Vertex move(float3 at : POSITION, float3 color : COLOR) { return { float4(at, 1), color }; }
