var<workgroup> limit_0 : u32;

var<workgroup> hits_0 : atomic<u32>;

var<private> group_size_0 : vec3<u32>;

var<private> group_count_0 : vec3<u32>;

@binding(0) @group(0) var<storage, read_write> result_0 : array<u32>;

fn threads_0() -> u32
{
    var s_0 : vec3<i32> = vec3<i32>(group_size_0);
    return u32(s_0.x * s_0.y * s_0.z);
}

@compute
@workgroup_size(4, 2, 1)
fn small(@builtin(global_invocation_id) id_0 : vec3<u32>, @builtin(num_workgroups) group_count_1 : vec3<u32>)
{
    group_size_0 = vec3<u32>(u32(4), u32(2), u32(1));
    group_count_0 = group_count_1;
    result_0[id_0.x] = threads_0() * group_count_0.x;
}

@compute
@workgroup_size(8, 1, 1)
fn large(@builtin(global_invocation_id) id_1 : vec3<u32>, @builtin(local_invocation_index) i_0 : u32)
{
    group_size_0 = vec3<u32>(u32(8), u32(1), u32(1));
    if(i_0 == u32(0))
    {
        limit_0 = id_1.y;
    }
    atomicAdd(&hits_0, u32(1));
    workgroupBarrier();
    result_0[id_1.x] = threads_0() + workgroupUniformLoad(&limit_0) + workgroupUniformLoad(&hits_0);
}
