// targets: spirv glsl hlsl dxil
// The code that repeats a loop of SPIR-V cannot end the shader.
RWStructuredBuffer<uint> opacity;

struct Seen { uint count; }

[ForceInline]
uint after(uint i)
{
    if (opacity[i] > 200)
        AcceptHitAndEndSearch();
    if (opacity[i] == 0)
        IgnoreHit();
    return i + 1;
}

[shader("anyhit")]
void main(inout Seen seen, BuiltInTriangleIntersectionAttributes at)
{
    for (uint i = PrimitiveIndex(); i < 100; i = after(i))
    {
        if (opacity[i] == 7)
            continue;
        seen.count += 1;
    }
}
