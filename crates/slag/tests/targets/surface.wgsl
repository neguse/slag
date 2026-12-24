diagnostic(off, derivative_uniformity);

struct Light_std140_0
{
    direction_0 : vec3<f32>,
    strength_0 : f32,
    color_0 : vec3<f32>,
};

struct SLANG_ParameterGroup_Frame_std140_0
{
    view_projection_0 : array<vec4<f32>, i32(4)>,
    lights_0 : array<Light_std140_0, i32(2)>,
    light_count_0 : i32,
};

@binding(0) @group(0) var<uniform> Frame_0 : SLANG_ParameterGroup_Frame_std140_0;

@binding(1) @group(0) var albedo_0 : texture_2d<f32>;

@binding(2) @group(0) var linear_sampler_0 : sampler;

struct Light_0
{
    direction_1 : vec3<f32>,
    strength_1 : f32,
    color_1 : vec3<f32>,
};

struct vertexInput_0
{
    @location(0) position_0 : vec3<f32>,
    @location(1) normal_1 : vec3<f32>,
    @location(2) uv_0 : vec2<f32>,
};

struct Varyings_0
{
    @builtin(position) position_1 : vec4<f32>,
    @location(0) normal_2 : vec3<f32>,
    @location(1) uv_1 : vec2<f32>,
    @interpolate(flat) @location(2) material_0 : u32,
};

struct pixelInput_0
{
    @location(0) normal_3 : vec3<f32>,
    @location(1) uv_2 : vec2<f32>,
    @interpolate(flat) @location(2) material_1 : u32,
};

struct pixelOutput_0
{
    @location(0) output_0 : vec4<f32>,
};

fn shade_0(light_0 : Light_0, normal_0 : vec3<f32>) -> vec3<f32>
{
    return light_0.color_1 * vec3<f32>(max(dot(normal_0, -light_0.direction_1), 0.0f) * light_0.strength_1);
}

@vertex
fn vertex_main(_S1 : vertexInput_0, @builtin(instance_index) id_0 : u32) -> Varyings_0
{
    return Varyings_0(vec4<f32>(_S1.position_0, 1.0f) * mat4x4<f32>(Frame_0.view_projection_0[u32(0)], Frame_0.view_projection_0[u32(1)], Frame_0.view_projection_0[u32(2)], Frame_0.view_projection_0[u32(3)]), _S1.normal_1, _S1.uv_0, id_0 % u32(4));
}

@fragment
fn fragment_main(_S2 : pixelInput_0, @builtin(position) i_position_0 : vec4<f32>, @builtin(front_facing) is_front_0 : bool) -> pixelOutput_0
{
    var _S3 : vec3<f32>;
    if(is_front_0)
    {
        _S3 = _S2.normal_3;
    }
    else
    {
        _S3 = -_S2.normal_3;
    }
    var normal_4 : vec3<f32> = normalize(_S3);
    var base_0 : vec4<f32> = textureSample(albedo_0, linear_sampler_0, _S2.uv_2);
    if(base_0.w < 0.5f)
    {
        discard;
    }
    var sum_0 : vec3<f32> = vec3<f32>(0.05000000074505806f);
    var n_0 : i32 = i32(0);
    for(;;)
    {
        if(!(n_0 < Frame_0.light_count_0))
        {
            break;
        }
        sum_0 = sum_0 + shade_0(Light_0(Frame_0.lights_0[n_0].direction_0, Frame_0.lights_0[n_0].strength_0, Frame_0.lights_0[n_0].color_0), normal_4);
        n_0 = n_0 + i32(1);
    }
    return pixelOutput_0(vec4<f32>(base_0.xyz * sum_0, select(0.5f, 1.0f, (_S2.material_1 == u32(0)))));
}
