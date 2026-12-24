// The whole content of a block can be a resource.
ParameterBlock<RWStructuredBuffer<int>> list;
ParameterBlock<Texture2D<float>> picture;

[shader("compute")]
[numthreads(4, 1, 1)]
void computeMain(uint3 id: SV_DispatchThreadID)
{
    list[id.x] = int(picture[id.xy]);
}
