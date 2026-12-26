@binding(1) @group(0) var<storage, read_write> result_0 : array<f32>;

struct GlobalParams_std140_0
{
    weights_0 : array<vec4<f32>, i32(4)>,
};

@binding(0) @group(0) var<uniform> globalParams_0 : GlobalParams_std140_0;

@compute
@workgroup_size(1, 1, 1)
fn compute(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    result_0[i32(0)] = globalParams_0.weights_0[id_0.x].x + globalParams_0.weights_0[u32(2)].x;
}
