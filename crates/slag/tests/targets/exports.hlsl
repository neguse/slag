struct Sample_0
{
    float3 place_0;
    uint is_hit_0;
};

RWStructuredBuffer<Sample_0> samples_0 : register(u0);

Texture2D<float4> image_0 : register(t0);

struct Sample_1
{
    float3 place_1;
    bool is_hit_1;
};

float weight_0(float3 n_0)
{
    return max(n_0.y, 0.10000000149011612f);
}

export
float shade(Sample_1 s_0, inout float light_0)
{
    light_0 = light_0 + weight_0(s_0.place_1);
    float _S1;
    if(s_0.is_hit_1)
    {
        _S1 = light_0;
    }
    else
    {
        _S1 = 0.0f;
    }
    return _S1;
}

export
void keep(uint i_0, Sample_1 s_1, out Sample_1 old_0)
{
    Sample_1 _S2 = { samples_0[i_0].place_0, bool(samples_0[i_0].is_hit_0) };
    old_0 = _S2;
    samples_0[i_0].place_0 = s_1.place_1;
    samples_0[i_0].is_hit_0 = uint(s_1.is_hit_1);
}

export
float4 texel(uint2 at_0)
{
    return image_0.Load(int3(at_0, int(0)));
}
