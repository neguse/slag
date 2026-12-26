struct pixelInput_0
{
    @location(0) at_0 : vec4<f32>,
};

struct Painted_0
{
    @location(0) flags_0 : vec2<u32>,
    @location(1) rows_0_0 : vec2<f32>,
    @location(2) rows_1_0 : vec2<f32>,
    @location(3) count_0 : u32,
};

@fragment
fn paint(_S1 : pixelInput_0) -> Painted_0
{
    return Painted_0(vec2<u32>((_S1.at_0.xy > vec2<f32>(0.0f))), _S1.at_0.xy, _S1.at_0.zw, u32(_S1.at_0.x));
}
