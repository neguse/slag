struct pixelInput_0
{
    @location(0) at_0 : vec2<f32>,
};

struct main_Result_0
{
    @location(2) glow_0 : vec4<f32>,
    @location(0) color_0 : vec4<f32>,
    @location(4) motion_0_0 : vec2<f32>,
    @location(5) motion_1_0 : vec2<f32>,
};

@fragment
fn main(_S1 : pixelInput_0) -> main_Result_0
{
    return main_Result_0(vec4<f32>(_S1.at_0, 0.0f, 1.0f), vec4<f32>(1.0f, _S1.at_0, 0.5f), _S1.at_0, -_S1.at_0);
}
