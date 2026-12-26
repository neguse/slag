@binding(0) @group(0) var image_0 : texture_2d<f32>;

@binding(1) @group(0) var images_0 : texture_2d_array<f32>;

@binding(2) @group(0) var solid_0 : texture_3d<i32>;

@binding(3) @group(0) var<storage, read_write> results_0 : array<vec4<f32>>;

@compute
@workgroup_size(4, 1, 1)
fn compute(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S2 : vec3<i32> = vec3<i32>(id_0) + vec3<i32>(i32(-100), i32(0), i32(0));
    results_0[id_0.x] = textureLoad(image_0, vec2<i32>(id_0.xy) + vec2<i32>(i32(8), i32(-9)), i32(0)) + vec4<f32>(textureLoad(images_0, _S2.xy, _S2.z, i32(1)).x) + vec4<f32>(textureLoad(solid_0, vec3<i32>(id_0) + vec3<i32>(i32(1), i32(2), i32(300)), i32(0))) + textureLoad(image_0, vec2<i32>(id_0.xy) + vec2<i32>(i32(-8), i32(7)), i32(1));
}
