// targets: spirv glsl metal hlsl dxil
struct Passed
{
    float4 position : SV_Position;
    int64_t4 many : MANY;
    uint64_t3 lines[2] : LINES;
    float2 after : AFTER;
};

[shader("vertex")]
Passed vertices(uint64_t2 pair, uint64_t3 many, float4 at)
{
    Passed p;
    p.position = at;
    p.many = int64_t4(uint64_t4(many, pair.x));
    p.lines[0] = many;
    p.lines[1] = many.zxy;
    p.after = at.xy;
    return p;
}

[shader("fragment")]
float4 pixels(Passed p) : SV_Target
{
    return float4(p.after, float(p.many.w + p.many.x), float(p.lines[1].z));
}
