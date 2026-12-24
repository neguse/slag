RWStructuredBuffer<int> list_0 : register(u0);

Texture2D<float> picture_0 : register(t0, space1);

[shader("compute")]
[numthreads(4, 1, 1)]
void computeMain(uint3 id_0 : SV_DispatchThreadID)
{
    list_0[id_0.x] = int(picture_0.Load(int3(id_0.xy, int(0))));
}
