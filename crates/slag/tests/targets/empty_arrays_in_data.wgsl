struct Light_std140_0
{
    @align(16) far_0 : f32,
};

struct Settings_std140_0
{
    many_0 : array<vec4<f32>, i32(8)>,
    @align(16) lights_0 : array<Light_std140_0, i32(2)>,
};

@binding(0) @group(0) var<uniform> settings_0 : Settings_std140_0;

struct Corner_0
{
    @builtin(position) place_0 : vec4<f32>,
    @location(0) lights_0_far_0 : f32,
    @location(1) lights_1_far_0 : f32,
    @location(2) share_0 : f32,
};

struct pixelInput_0
{
    @location(0) lights_0_far_1 : f32,
    @location(1) lights_1_far_1 : f32,
    @location(2) share_1 : f32,
};

struct pixelOutput_0
{
    @location(0) output_0 : vec4<f32>,
};

@vertex
fn corner(@builtin(vertex_index) id_0 : u32) -> Corner_0
{
    var _S2 : f32 = settings_0.many_0[id_0].x;
    var _S3 : f32;
    if(id_0 < u32(0))
    {
        var _S4 : f32 = 0.0f;
        _S3 = 0.0f + _S4;
    }
    else
    {
        _S3 = 0.0f;
    }
    return Corner_0(settings_0.many_0[id_0], 0.0f, 0.0f, _S2 + _S3);
}

@fragment
fn colour(_S5 : pixelInput_0, @builtin(position) c_place_0 : vec4<f32>) -> pixelOutput_0
{
    return pixelOutput_0(vec4<f32>(_S5.share_1 + _S5.lights_1_far_1));
}
