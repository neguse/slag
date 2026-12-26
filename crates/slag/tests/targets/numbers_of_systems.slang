// A system value that exists once is the same with any number behind its name.

struct Passed
{
    float4 place : SV_Position1;
    float4 color : COLOR1;
};

[shader("vertex")]
Passed vertex(uint i : SV_VertexID2, uint k : SV_InstanceID1)
{
    return { float4(i, k, 0, 1), float4(k) };
}

[shader("fragment")]
float4 fragment(Passed v, bool front : SV_IsFrontFace3) : SV_Target0
{
    return front ? v.color : v.place;
}
