@binding(0) @group(0) var<storage, read_write> list_0 : array<i32>;

@binding(0) @group(1) var picture_0 : texture_2d<f32>;

@binding(0) @group(2) var<uniform> scale_0 : i32;

struct Tints_std140_0
{
    @align(16) bias_0 : f32,
};

@binding(0) @group(3) var<uniform> tints_0 : Tints_std140_0;

@binding(1) @group(3) var<uniform> tints_main_0 : f32;

@binding(2) @group(3) var<uniform> tints_turn_0 : array<vec4<f32>, i32(2)>;

@compute
@workgroup_size(4, 1, 1)
fn computeMain(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    list_0[id_0.x] = i32(textureLoad(picture_0, id_0.xy, i32(0)).x + (tints_main_0 + tints_turn_0[i32(1)].xy.x + tints_0.bias_0)) * scale_0;
}
