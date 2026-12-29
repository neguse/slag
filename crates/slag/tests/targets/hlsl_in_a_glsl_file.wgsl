requires immediate_address_space;

struct Push_std430_0
{
    model_0 : mat4x4<f32>,
    first_0 : u32,
};

var<immediate> push_0 : Push_std430_0;

struct SLANG_ParameterGroup_Scene_std140_0
{
    projection_0 : array<vec4<f32>, i32(4)>,
    scales_0 : array<vec4<f32>, i32(2)>,
    bias_0 : f32,
};

@binding(1) @group(0) var<uniform> Scene_0 : SLANG_ParameterGroup_Scene_std140_0;

struct vertexInput_0
{
    @location(0) position_0 : vec3<f32>,
    @location(2) uv_0 : vec2<f32>,
};

struct Output_0
{
    @builtin(position) position_1 : vec4<f32>,
    @location(1) uv_1 : vec2<f32>,
};

@vertex
fn main(_S1 : vertexInput_0, @builtin(vertex_index) vertex_0 : u32) -> Output_0
{
    var output_0 : vec4<f32> = (vec4<f32>(_S1.position_0, 1.0f) * mat4x4<f32>(push_0.model_0[u32(0)], push_0.model_0[u32(1)], push_0.model_0[u32(2)], push_0.model_0[u32(3)]) * vec4<f32>(Scene_0.scales_0[(vertex_0 + push_0.first_0) & u32(1)].x)) * mat4x4<f32>(Scene_0.projection_0[u32(0)], Scene_0.projection_0[u32(1)], Scene_0.projection_0[u32(2)], Scene_0.projection_0[u32(3)]);
    return Output_0(output_0, _S1.uv_0 + vec2<f32>(Scene_0.bias_0));
}
