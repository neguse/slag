struct Passed_0
{
    @builtin(position) place_0 : vec4<f32>,
    @location(0) color_0 : vec4<f32>,
};

struct pixelInput_0
{
    @location(0) color_1 : vec4<f32>,
};

struct pixelOutput_0
{
    @location(0) output_0 : vec4<f32>,
};

@vertex
fn vertex(@builtin(vertex_index) i_0 : u32, @builtin(instance_index) k_0 : u32) -> Passed_0
{
    var _S2 : f32 = f32(k_0);
    return Passed_0(vec4<f32>(f32(i_0), _S2, 0.0f, 1.0f), vec4<f32>(_S2));
}

@fragment
fn fragment(_S3 : pixelInput_0, @builtin(position) v_place_0 : vec4<f32>, @builtin(front_facing) front_0 : bool) -> pixelOutput_0
{
    return pixelOutput_0(select(v_place_0, _S3.color_1, front_0));
}
