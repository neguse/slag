static float offsets_0[3L] = { 0.5f, 1.0f, 2.0f };

RWStructuredBuffer<float> result_0 : register(u0);

struct Light_0
{
    int kind_0;
    float3 at_2;
};

struct Lights_0
{
    float scale_0;
    Light_0 all_0[2L];
};

static const float _S3[4L] = { 1.0f, 2.0f, 3.0f, 4.0f };

[noinline]
void add_0(inout float numbers_0[4L], uint k_0, float x_0)
{
    numbers_0[k_0] = numbers_0[k_0] + x_0;
    uint _S1 = k_0 % 3U;
    offsets_0[_S1] = offsets_0[_S1] + x_0;
}

[noinline]
float at_0(float numbers_1[4L], uint k_1)
{
    return numbers_1[k_1] + offsets_0[k_1 % 3U];
}

Lights_0 near_0(float3 at_1)
{
    Light_0 l_0[2L];
    float l_1 = at_1.x;
    int i_0 = int(0);
    for(;;)
    {
        if(!(i_0 < 2L))
        {
            break;
        }
        l_0[i_0].kind_0 = i_0;
        l_0[i_0].at_2 = at_1 * float(i_0);
        i_0 = i_0 + 1L;
    }
    Lights_0 _S2 = { l_1, l_0 };
    return _S2;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void search(uint3 id_0 : SV_DispatchThreadID)
{
    float numbers_2[4L] = _S3;
    if(id_0.y == 1U)
    {
        numbers_2[1L] = 9.0f;
    }
    add_0(numbers_2, id_0.x, 0.25f);
    result_0[int(0)] = at_0(numbers_2, id_0.z);
    Light_0 first_0[2L] = near_0(float3(id_0)).all_0;
    Light_0 second_0[2L] = first_0;
    second_0[1L].kind_0 = 7L;
    result_0[1L] = first_0[id_0.x].at_2.y + float(second_0[id_0.x].kind_0);
    float4 corners_0[3L] = { (float4)float(id_0.x), (float4)float(id_0.y), (float4)float(id_0.z) };
    result_0[2L] = corners_0[id_0.x].w;
}
