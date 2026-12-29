struct pixelInput_0
{
    @location(0) at_0 : vec2<f32>,
};

struct paint_Result_0
{
    @location(3) color_0 : vec4<f32>,
    @location(4) glow_0 : vec4<f32>,
    @location(0) free_0 : vec4<f32>,
    @location(1) near_0 : vec4<f32>,
};

struct pixelInput_1
{
    @location(0) at_1 : vec2<f32>,
};

struct Named_0
{
    @location(0) one_0 : vec4<f32>,
    @location(2) two_0 : vec4<f32>,
};

@fragment
fn paint(_S1 : pixelInput_0) -> paint_Result_0
{
    return paint_Result_0(_S1.at_0.xyxy, _S1.at_0.yxyx, _S1.at_0.xxyy, _S1.at_0.yyxx);
}

@fragment
fn name(_S2 : pixelInput_1) -> Named_0
{
    return Named_0(_S2.at_1.xyxy, _S2.at_1.yxyx);
}
