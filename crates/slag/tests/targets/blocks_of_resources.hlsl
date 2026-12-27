RWStructuredBuffer<int> list_0 : register(u0);

Texture2D<float> picture_0 : register(t0, space1);

cbuffer scale_0 : register(b0, space2)
{
    int scale_0;
}

struct Tints_0
{
    float bias_0;
};

cbuffer tints_0 : register(b0, space3)
{
    Tints_0 tints_0;
}

cbuffer tints_main_0 : register(b1, space3)
{
    float tints_main_0;
}

cbuffer tints_turn_0 : register(b2, space3)
{
    float2 tints_turn_0[2L];
}

[shader("compute")]
[numthreads(4, 1, 1)]
void computeMain(uint3 id_0 : SV_DispatchThreadID)
{
    list_0[id_0.x] = int(uint(int(picture_0.Load(int3(id_0.xy, int(0))) + (tints_main_0 + tints_turn_0[1L].x + tints_0.bias_0))) * uint(scale_0));
}
