@binding(0) @group(0) var<storage, read_write> out_0 : array<u32>;

@compute
@workgroup_size(4, 2, 1)
fn main_cs(@builtin(global_invocation_id) thread_0 : vec3<u32>, @builtin(workgroup_id) group_0 : vec3<u32>, @builtin(local_invocation_id) local_0 : vec3<u32>, @builtin(local_invocation_index) index_0 : u32)
{
    out_0[index_0] = ((thread_0 + group_0) * local_0).y;
}
