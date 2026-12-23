@binding(0) @group(0) var base_texture_0 : texture_2d<f32>;

@binding(1) @group(0) var base_sampler_0 : sampler;

@binding(2) @group(0) var layers_texture_0 : binding_array<texture_2d<f32>, i32(3)>;

@binding(3) @group(0) var layers_sampler_0 : binding_array<sampler, i32(3)>;

@binding(4) @group(0) var shadow_texture_0 : texture_depth_2d;

@binding(5) @group(0) var shadow_sampler_0 : sampler_comparison;

@binding(6) @group(0) var plain_0 : texture_2d<f32>;

@binding(7) @group(0) var smooth_0 : sampler;

@binding(8) @group(0) var<storage, read_write> colors_0 : array<vec4<f32>>;

fn GetDimensions_0(width_0 : ptr<function, u32>, height_0 : ptr<function, u32>)
{
    var size_0 : vec2<u32> = textureDimensions(base_texture_0);
    *width_0 = size_0.x;
    *height_0 = size_0.y;
}

fn Load_0(location_0 : vec3<i32>) -> vec4<f32>
{
    return textureLoad(base_texture_0, location_0.xy, location_0.z);
}

fn read_0(at_0 : vec2<f32>) -> vec4<f32>
{
    var width_1 : u32;
    var height_1 : u32;
    GetDimensions_0(&width_1, &height_1);
    return textureSampleLevel(base_texture_0, base_sampler_0, at_0, 0.0f) + Load_0(vec3<i32>(vec2<i32>(at_0 * vec2<f32>(f32(width_1), f32(height_1))), i32(0)));
}

fn GetDimensions_1(this_0 : u32, width_2 : ptr<function, u32>, height_2 : ptr<function, u32>)
{
    var size_1 : vec2<u32> = textureDimensions(layers_texture_0[this_0]);
    *width_2 = size_1.x;
    *height_2 = size_1.y;
}

fn Load_1(this_1 : u32, location_1 : vec3<i32>) -> vec4<f32>
{
    return textureLoad(layers_texture_0[this_1], location_1.xy, location_1.z);
}

fn read_1(t_0 : u32, at_1 : vec2<f32>) -> vec4<f32>
{
    var width_3 : u32;
    var height_3 : u32;
    GetDimensions_1(t_0, &width_3, &height_3);
    return textureSampleLevel(layers_texture_0[t_0], layers_sampler_0[t_0], at_1, 0.0f) + Load_1(t_0, vec3<i32>(vec2<i32>(at_1 * vec2<f32>(f32(width_3), f32(height_3))), i32(0)));
}

fn GetDimensions_2(width_4 : ptr<function, u32>, height_4 : ptr<function, u32>)
{
    var size_2 : vec2<u32> = textureDimensions(plain_0);
    *width_4 = size_2.x;
    *height_4 = size_2.y;
}

fn Load_2(location_2 : vec3<i32>) -> vec4<f32>
{
    return textureLoad(plain_0, location_2.xy, location_2.z);
}

fn read_2(at_2 : vec2<f32>) -> vec4<f32>
{
    var width_5 : u32;
    var height_5 : u32;
    GetDimensions_2(&width_5, &height_5);
    return textureSampleLevel(plain_0, smooth_0, at_2, 0.0f) + Load_2(vec3<i32>(vec2<i32>(at_2 * vec2<f32>(f32(width_5), f32(height_5))), i32(0)));
}

@compute
@workgroup_size(4, 1, 1)
fn mix_both(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var at_3 : vec2<f32> = vec2<f32>(id_0.xy) * vec2<f32>(0.25f);
    var _S2 : vec4<f32> = read_0(at_3);
    var _S3 : vec4<f32> = read_1(u32(1), at_3);
    var c_0 : vec4<f32> = _S2 + _S3;
    var _S4 : vec4<f32> = read_2(at_3);
    colors_0[id_0.x] = (c_0 + _S4) * vec4<f32>(textureSampleCompareLevel(shadow_texture_0, shadow_sampler_0, at_3, 0.5f));
}
