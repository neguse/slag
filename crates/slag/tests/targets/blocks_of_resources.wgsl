@binding(0) @group(0) var<storage, read_write> list_0 : array<i32>;

@binding(0) @group(1) var picture_0 : texture_2d<f32>;

@compute
@workgroup_size(4, 1, 1)
fn computeMain(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    list_0[id_0.x] = i32(textureLoad(picture_0, id_0.xy, i32(0)).x);
}
