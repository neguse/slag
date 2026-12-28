// targets: spirv hlsl dxil
// What the program can also write has loads with a status, too. An `out uint` is a status, and an `int2` is an offset.
RWTexture1D<float> line;
RWTexture2D<float4> image;
RWTexture2DArray<uint2> images;
RWTexture3D<int4> solid;
RasterizerOrderedTexture2D<float4> layers;
Buffer<float4> given;
RWBuffer<uint> counts;
RasterizerOrderedBuffer<int4> totals;

[shader("fragment")]
float4 shade(float4 at : SV_Position) : SV_Target
{
    int3 p = int3(at.xyz);
    uint codes[9];
    float4 sum = line.Load(p.x, codes[0]);
    sum += image.Load(p.xy, codes[1]);
    sum.xy += images.Load(p, codes[2]);
    sum += solid.Load(p, codes[3]);
    sum += layers.Load(p.xy, codes[4]);
    sum += given.Load(p.x, codes[5]);
    sum += counts.Load(p.x, codes[6]);
    sum += totals.Load(p.x, codes[7]);
    sum += image.Load(p.xy, p.yx, codes[8]);
    bool all = true;
    for (int i = 0; i < 9; i++)
        all = all && CheckAccessFullyMapped(codes[i]);
    return all ? sum : image.Load(p.xy, p.yx);
}
