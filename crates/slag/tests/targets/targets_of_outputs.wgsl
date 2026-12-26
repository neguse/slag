struct pixelInput_0
{
    @location(0) at_0 : vec2<f32>,
};

struct Painted_0
{
    @location(1) first_0 : vec4<f32>,
    @location(0) chosen_0 : vec4<f32>,
    @location(3) last_0_0 : vec4<f32>,
    @location(4) last_1_0 : vec4<f32>,
    @location(2) other_0 : vec4<f32>,
};

@fragment
fn fragment(_S1 : pixelInput_0) -> Painted_0
{
    return Painted_0(_S1.at_0.xyxy, _S1.at_0.yxyx, _S1.at_0.xxyy, _S1.at_0.yyxx, _S1.at_0.yxxy);
}
