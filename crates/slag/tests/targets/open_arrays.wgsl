@binding(0) @group(0) var textures_texture_0 : binding_array<texture_2d<f32>, i32(4)>;

@binding(1) @group(0) var textures_sampler_0 : binding_array<sampler, i32(4)>;

@binding(2) @group(0) var depths_0 : binding_array<texture_2d<f32>, i32(2)>;

@binding(3) @group(0) var<storage, read_write> result_0 : array<vec4<f32>>;

fn Set_at_0(i_0 : u32, uv_0 : vec2<f32>) -> vec4<f32>
{
    var _S1 : u32 = i_0;
    return textureSampleLevel(textures_texture_0[_S1], textures_sampler_0[_S1], uv_0, 0.0f);
}

fn blend_0(i_1 : u32) -> vec4<f32>
{
    return Set_at_0(i_1, vec2<f32>(0.5f)) + Set_at_0(i_1 + u32(1), vec2<f32>(0.25f));
}

fn both_0(i_2 : u32) -> vec4<f32>
{
    return blend_0(i_2);
}

@compute
@workgroup_size(1, 1, 1)
fn run(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S3 : vec3<i32> = vec3<i32>(id_0);
    result_0[i32(0)] = both_0(id_0.x) * vec4<f32>(textureLoad(depths_0[id_0.y], _S3.xy, _S3.z).x);
}
