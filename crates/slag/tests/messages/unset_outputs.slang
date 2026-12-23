// Outputs and fields that a function has to set before it returns.
void forgets(out float x) { }
void reads(out float x)
{
    float before = x;
    x = before + 1;
}
void sometimes(bool c, out float x)
{
    if (c)
        return;
    x = 1;
}
void on_all_ways(bool c, out float x)
{
    if (c)
    {
        x = 2;
        return;
    }
    x = 1;
}
void part(out float2 x) { x.x = 1; }
void several(out float a, out float b, out float c) { b = 1; }

struct Sphere
{
    float3 center;
    float radius;
    float weight = 1;
    __init(float r) { radius = r; }
    __init(float3 c, float r) { center = c; radius = r; }
}
struct Many
{
    int a, b, c, d, e, f, g;
    __init() { }
}
