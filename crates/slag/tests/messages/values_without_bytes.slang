// targets: spirv glsl hlsl dxil wgsl
// What is no number has nothing that a buffer of bytes could hold.
RWByteAddressBuffer bytes;

[shader("compute")]
[numthreads(1, 1, 1)]
void searches()
{
    RayQuery<0> query;
    bytes.Store(0, query);
}

[shader("compute")]
[numthreads(1, 1, 1)]
void texts()
{
    bytes.Store(0, "text");
}

[shader("compute")]
[numthreads(1, 1, 1)]
void resources()
{
    Texture2D<float4> image;
    bytes.Store(0, image);
}
