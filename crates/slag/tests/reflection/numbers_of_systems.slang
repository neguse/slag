// The number behind a system value changes nothing in a shader, but a host reads it.
struct Passed
{
    float4 place : SV_Position1;
    float4 color : COLOR1;
}

[shader("vertex")]
Passed vertex(uint i : SV_VertexID2)
{
    return { float4(i), float4(i) };
}

[shader("fragment")]
float4 fragment(Passed v, bool front : SV_IsFrontFace3) : SV_Target1
{
    return front ? v.color : v.place;
}
