// targets: spirv glsl
// The texels that a sample would read.

Texture2D colors;
Texture3D volume;
SamplerState s;
RWStructuredBuffer<uint> result;

uint mix(TextureFootprint2D f)
{
    return f.anchor.x ^ f.offset.y ^ f.mask.x ^ f.lod ^ f.granularity ^ uint(f.isSingleLevel);
}

[shader("fragment")]
void ask(float3 uv : UV, nointerpolation uint size : SIZE)
{
    uint r = mix(colors.queryFootprintCoarse(size, s, uv.xy));
    r ^= mix(colors.queryFootprintFineBias(size, s, uv.xy, 1));
    r ^= mix(colors.queryFootprintCoarseLevel(size, s, uv.xy, 2));
    r ^= mix(colors.queryFootprintFineGradClamp(size, s, uv.xy, ddx(uv.xy), ddy(uv.xy), 0.5));
    r ^= volume.queryFootprintFine(size, s, uv).anchor.z;
    result[0] = r;
}
