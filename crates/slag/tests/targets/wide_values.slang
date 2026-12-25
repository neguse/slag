// targets: spirv glsl hlsl dxil
struct Passed
{
    float4 position : SV_Position;
    nointerpolation uint64_t4 many : MANY;
    nointerpolation double3 lines[2] : LINES;
    float2 after : AFTER;
};

[shader("vertex")]
Passed vertices(double3x3 turn, uint64_t2 pair, uint64_t3 many, float4 at)
{
    Passed p;
    p.position = float4(float3(mul(turn, double3(at.xyz))), at.w);
    p.many = uint64_t4(many, pair.x);
    p.lines[0] = turn[0];
    p.lines[1] = turn[1];
    p.after = at.xy;
    return p;
}

[shader("fragment")]
float4 pixels(Passed p) : SV_Target
{
    return float4(p.after, float(p.many.w + p.many.x), float(p.lines[1].z));
}
