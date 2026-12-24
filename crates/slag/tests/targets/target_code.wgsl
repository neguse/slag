enable f16;
// Before all code.

@binding(0) @group(0) var image_0 : texture_2d<f32>;

@binding(1) @group(0) var pair_texture_0 : texture_2d<f32>;

@binding(2) @group(0) var pair_sampler_0 : sampler;

@binding(3) @group(0) var smooth_sampler_0 : sampler;

struct pixelInput_0
{
    @location(0) at_0 : vec2<f32>,
    @location(1) @interpolate(flat) k_0 : vec2<i32>,
};

struct pixelOutput_0
{
    @location(0) output_0 : vec4<f32>,
};

fn one_of_0(x_0 : f32) -> f32
{
    return x_0 + 1.0f;
}

fn special_0(x_1 : f32) -> f32
{
    return x_1 * 3.0f;
}

fn with_needs_0(x_2 : f32) -> f32
{
    return x_2 - 1.0f;
}

@fragment
fn pixel(_S1 : pixelInput_0) -> pixelOutput_0
{
    var whole_0 : f32;
    (whole_0) = floor((_S1.at_0.x * 7.0f));
    var n_0 : vec2<i32> = (vec2<i32>(_S1.k_0.x, i32(3)));
    var a_0 : f32 = _S1.at_0.y;
    var b_0 : f32 = max(_S1.at_0.x, 0.5f);
    var f_0 : vec2<f32> = (vec2<f32>(a_0, b_0));
    var _S2 : vec4<f32> = (textureSampleLevel((image_0), (smooth_sampler_0), (_S1.at_0), 0));
    var _S3 : vec4<f32> = (textureSampleLevel((pair_texture_0), (pair_sampler_0), (_S1.at_0), 0));
    var c_0 : vec4<f32> = _S2 + _S3;
    var _S4 : f32 = (((whole_0) * 4.0f));
    var _S5 : vec4<f32> = c_0 * vec4<f32>(_S4) + vec4<f32>(f_0, vec2<f32>(n_0)) + vec4<f32>(one_of_0(_S1.at_0.x) * special_0(_S1.at_0.y));
    var _S6 : f32 = with_needs_0(_S1.at_0.x);
    var _S7 : vec4<f32> = _S5 + vec4<f32>(_S6);
    var _S8 : f32 = (((_S1.at_0.y) + 2));
    return pixelOutput_0(_S7 + vec4<f32>(_S8));
}
