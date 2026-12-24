@binding(0) @group(0) var image_0 : texture_2d<f32>;

@binding(1) @group(0) var taps_0 : sampler;

@binding(2) @group(0) var<storage, read> keys_0 : array<i32>;

struct pixelInput_0
{
    @location(0) uv_0 : vec2<f32>,
};

struct pixelOutput_0
{
    @location(0) output_0 : vec4<f32>,
};

struct pixelInput_1
{
    @location(0) uv_1 : vec2<f32>,
    @interpolate(flat) @location(1) key_0 : i32,
};

struct pixelOutput_1
{
    @location(0) output_1 : vec4<f32>,
};

@fragment
fn blur(_S1 : pixelInput_0) -> pixelOutput_0
{
    return pixelOutput_0(vec4<f32>(0.0f) + textureSampleLevel(image_0, taps_0, _S1.uv_0, 0.0f, vec2<i32>(i32(-1), i32(0))) * vec4<f32>(0.25f) + textureSampleLevel(image_0, taps_0, _S1.uv_0, 0.0f, vec2<i32>(i32(0))) * vec4<f32>(0.5f) + textureSampleLevel(image_0, taps_0, _S1.uv_0, 0.0f, vec2<i32>(i32(1), i32(0))) * vec4<f32>(0.25f));
}

@fragment
fn find(_S2 : pixelInput_1) -> pixelOutput_1
{
    var found_0 : i32;
    if(keys_0[i32(0)] == _S2.key_0)
    {
        found_0 = i32(0);
    }
    else
    {
        if(keys_0[i32(1)] == _S2.key_0)
        {
            found_0 = i32(1);
        }
        else
        {
            if(keys_0[i32(2)] == _S2.key_0)
            {
                found_0 = i32(2);
            }
            else
            {
                found_0 = i32(-1);
            }
        }
    }
    var sum_0 : vec4<f32> = vec4<f32>(0.0f) + textureSampleLevel(image_0, taps_0, _S2.uv_1, 1.0f, vec2<i32>(i32(0), i32(1))) + textureSampleLevel(image_0, taps_0, _S2.uv_1, 2.0f, vec2<i32>(i32(0), i32(2))) + textureSampleLevel(image_0, taps_0, _S2.uv_1, 2.0f, vec2<i32>(i32(1), i32(2)));
    return pixelOutput_1(sum_0 * vec4<f32>(f32(found_0)));
}
