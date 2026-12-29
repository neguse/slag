@binding(0) @group(0) var<storage, read_write> result_0 : array<u32>;

@compute
@workgroup_size(1, 1, 1)
fn main(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var x_0 : u32 = id_0.x + u32(10);
    result_0[i32(0)] = x_0;
    result_0[i32(1)] = x_0;
}
