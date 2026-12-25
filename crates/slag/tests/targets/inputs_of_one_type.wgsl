struct vertexInput_0
{
    @location(0) at_0 : vec4<f32>,
    @location(1) size_0 : f32,
    @location(2) at_1_0 : vec4<f32>,
    @location(3) size_1_0 : f32,
};

struct vertexOutput_0
{
    @builtin(position) output_0 : vec4<f32>,
};

@vertex
fn mixes(_S1 : vertexInput_0) -> vertexOutput_0
{
    return vertexOutput_0(_S1.at_0 * vec4<f32>(_S1.size_0) + _S1.at_1_0 * vec4<f32>(_S1.size_1_0));
}
