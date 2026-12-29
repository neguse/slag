enable dual_source_blending;

struct pixelInput_0
{
    @location(0) tint_0 : vec4<f32>,
};

struct main_Result_0
{
    @location(0) @blend_src(0) color_0 : vec4<f32>,
    @location(0) @blend_src(1) factor_0 : vec4<f32>,
};

@fragment
fn main(_S1 : pixelInput_0) -> main_Result_0
{
    return main_Result_0(_S1.tint_0, vec4<f32>(_S1.tint_0.w));
}
