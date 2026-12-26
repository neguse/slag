var<workgroup> shared_0 : array<f32, i32(4)>;

@binding(0) @group(0) var<storage, read_write> result_0 : array<f32>;

struct Pack_std430_0
{
    @align(16) list_0 : array<f32, i32(3)>,
    pair_0 : vec2<f32>,
    grid_0 : array<vec3<f32>, i32(3)>,
};

@binding(1) @group(0) var<storage, read_write> packs_0 : array<Pack_std430_0>;

@compute
@workgroup_size(1, 1, 1)
fn compute(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S2 : u32 = id_0.x;
    var p_0 : f32 = packs_0[_S2].list_0[u32(2)];
    var _S3 : vec3<f32> = packs_0[_S2].grid_0[u32(0)];
    var _S4 : vec3<f32> = packs_0[_S2].grid_0[u32(2)];
    var p_1 : vec2<f32> = packs_0[_S2].pair_0;
    p_1.y = 2.0f;
    var _S5 : u32 = id_0.x;
    packs_0[_S5].list_0[u32(0)] = packs_0[_S2].list_0[u32(0)];
    packs_0[_S5].list_0[u32(1)] = 2.0f;
    packs_0[_S5].list_0[u32(2)] = p_0;
    packs_0[_S5].pair_0 = p_1;
    packs_0[_S5].grid_0[u32(0)] = _S3;
    packs_0[_S5].grid_0[u32(1)] = vec3<f32>(3.0f, 4.0f, 3.0f);
    packs_0[_S5].grid_0[u32(2)] = _S4;
    var _S6 : f32 = 0.0f;
    result_0[i32(0)] = 0.0f + _S6 + 0.0f + 8.0f;
    shared_0[i32(2)] = 1.0f;
    result_0[i32(1)] = 0.0f + shared_0[i32(2)];
    var _S7 : f32 = 0.0f;
    var _S8 : f32 = 0.0f + _S7;
    result_0[i32(3)] = 5.0f;
    result_0[i32(2)] = _S8 + (result_0[i32(3)] + packs_0[i32(3)].list_0[i32(1)]);
}
