// targets: spirv glsl
// The type of a pointer says by which rules the memory behind it is laid out, whatever the rules of buffers are.
struct Part
{
    float3 color;
    uint count;
    bool first;
    bool second;
    float2x3 turn;
    float2 corners[2];
};

cbuffer Places
{
    LayoutPtr<Part, Std140DataLayout> std140;
    LayoutPtr<Part, Std430DataLayout> std430;
    LayoutPtr<Part, ScalarDataLayout> scalar;
    LayoutPtr<float3, Std430DataLayout> padded;
    LayoutPtr<float3, ScalarDataLayout> dense;
}

RWStructuredBuffer<float> result;

float read<L : IBufferDataLayout>(LayoutPtr<Part, L> p, uint i)
{
    return p[i].color.x + p[i].count + (p[i].second ? 1 : 2) + p[1].turn[1].y + p->corners[i].y;
}

[shader("compute")] [numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    result[0] = read(std140, id.x);
    result[1] = read(std430, id.x);
    result[2] = read(scalar, id.x);
    result[4] = padded[id.x].z + dense[id.x].z + (padded + 2)->y;
    std430->count = 4;
    // The copy has to turn every part, because the two do not lie alike.
    Part whole = *std430;
    *scalar = whole;
}
