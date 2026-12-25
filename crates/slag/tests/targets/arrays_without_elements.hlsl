Texture2D<float4> first_0 : register(t0);

Texture2D<float4> second_0 : register(t1);

struct Material_0
{
    float4 color_0;
};

cbuffer material_0 : register(b0)
{
    Material_0 material_0;
}

Texture2D<float4> material_base_0[1L] : register(t2);

RWStructuredBuffer<float4> result_0 : register(u0);

[shader("compute")]
[numthreads(1, 1, 1)]
void run(uint3 id_0 : SV_DispatchThreadID)
{
    float4 sum_0 = first_0.Load(int3((int2)int(0), int(0))) + second_0.Load(int3((int2)int(0), int(0)));
    int i_0 = int(0);
    for(;;)
    {
        if(!(i_0 < int(0)))
        {
            break;
        }
        sum_0 = sum_0 + ((float4)0.0f + (float4)0.0f) + ((float4)0.0f + (float4)0.0f);
        i_0 = i_0 + 1L;
    }
    result_0[int(0)] = sum_0 + material_0.color_0 + material_base_0[0U].Load(int3((int2)int(0), int(0)));
}
