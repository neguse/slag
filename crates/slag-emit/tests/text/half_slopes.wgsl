diagnostic(off, derivative_uniformity);
enable f16;

struct pixelInput_0
{
    @location(0) a_0 : vec2<f16>,
    @location(1) b_0 : f16,
};

struct Out_0
{
    @location(0) color_0 : vec4<f16>,
};

@fragment
fn fs(_S1 : pixelInput_0) -> Out_0
{
    return Out_0(vec4<f16>(vec2<f16>(dpdx(vec2<f32>(_S1.a_0))) + vec2<f16>(dpdyFine(vec2<f32>(_S1.a_0))), f16(fwidthCoarse(f32(_S1.b_0))), _S1.b_0));
}
