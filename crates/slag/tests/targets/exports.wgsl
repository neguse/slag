struct Sample_std430_0
{
    place_0 : vec3<f32>,
    is_hit_0 : u32,
};

@binding(0) @group(0) var<storage, read_write> samples_0 : array<Sample_std430_0>;

@binding(1) @group(0) var image_0 : texture_2d<f32>;

struct Sample_0
{
    place_1 : vec3<f32>,
    is_hit_1 : bool,
};

fn weight_0(n_0 : vec3<f32>) -> f32
{
    return max(n_0.y, 0.10000000149011612f);
}

fn shade(s_0 : Sample_0, light_0 : ptr<function, f32>) -> f32
{
    *light_0 = *light_0 + weight_0(s_0.place_1);
    var _S1 : f32;
    if(s_0.is_hit_1)
    {
        _S1 = *light_0;
    }
    else
    {
        _S1 = 0.0f;
    }
    return _S1;
}

fn keep(i_0 : u32, s_1 : Sample_0, old_0 : ptr<function, Sample_0>)
{
    *old_0 = Sample_0(samples_0[i_0].place_0, bool(samples_0[i_0].is_hit_0));
    samples_0[i_0].place_0 = s_1.place_1;
    samples_0[i_0].is_hit_0 = u32(s_1.is_hit_1);
}

fn texel(at_0 : vec2<u32>) -> vec4<f32>
{
    return textureLoad(image_0, at_0, i32(0));
}
