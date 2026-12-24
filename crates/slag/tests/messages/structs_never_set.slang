// targets: spirv hlsl
// Structs with resources of which nothing has been set. Those that have at least some value are allowed.

RWStructuredBuffer<float4> colors;

struct Material
{
    Texture2D<float4> color;
    float rough;
}

float4 shade(Material m)
{
    return m.color.Load(int3(0)) * m.rough;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void draw()
{
    Material some;
    some.rough = 1;
    colors[0] = shade(some);
    Material other;
    colors[1] = shade(other);
}
