diagnostic(off, derivative_uniformity);

struct Camera_std140_0
{
    matrix_0 : array<vec4<f32>, i32(4)>,
    eye_0 : vec3<f32>,
    time_0 : f32,
};

@binding(0) @group(0) var<uniform> camera_0 : Camera_std140_0;

@binding(0) @group(1) var albedo_0 : texture_2d<f32>;

@binding(0) @group(2) var linear_0 : sampler;

struct vertexInput_0
{
    @location(0) position_0 : vec3<f32>,
    @location(1) normal_0 : vec3<f32>,
    @location(2) uv_0 : vec2<f32>,
};

struct Varyings_0
{
    @builtin(position) clip_0 : vec4<f32>,
    @location(0) uv_1 : vec2<f32>,
    @interpolate(linear, centroid) @location(1) light_0 : f32,
    @interpolate(flat) @location(2) id_0 : u32,
};

struct pixelInput_0
{
    @location(0) uv_2 : vec2<f32>,
    @interpolate(linear, centroid) @location(1) light_1 : f32,
    @interpolate(flat) @location(2) id_1 : u32,
};

struct Targets_0
{
    @location(0) color_0 : vec4<f32>,
    @location(1) glow_0 : vec2<f32>,
    @builtin(frag_depth) depth_0 : f32,
};

@vertex
fn vs_main(_S1 : vertexInput_0, @builtin(vertex_index) vid_0 : u32, @builtin(instance_index) iid_0 : u32) -> Varyings_0
{
    var _S2 : Varyings_0 = Varyings_0(vec4<f32>(_S1.position_0, 1.0f) * mat4x4<f32>(camera_0.matrix_0[i32(0)], camera_0.matrix_0[i32(1)], camera_0.matrix_0[i32(2)], camera_0.matrix_0[i32(3)]), _S1.uv_0, saturate(dot(_S1.normal_0, normalize(camera_0.eye_0 - _S1.position_0))), vid_0 + u32(i32(iid_0)));
    return _S2;
}

@fragment
fn fs_main(_S3 : pixelInput_0, @builtin(position) clip_1 : vec4<f32>, @builtin(front_facing) front_0 : bool) -> Targets_0
{
    var _S4 : vec4<f32> = textureSample(albedo_0, linear_0, _S3.uv_2);
    var _S5 : vec4<f32> = _S4 * vec4<f32>(_S3.light_1);
    var result_0 : Targets_0;
    result_0.color_0 = select(_S4, _S5, front_0);
    result_0.glow_0 = vec2<f32>(f32(_S3.id_1));
    result_0.depth_0 = clip_1.z;
    if(_S4.w < 0.5f)
    {
        discard;
    }
    return result_0;
}
