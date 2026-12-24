struct Job_std430_0
{
    at_0 : vec3<f32>,
    kind_0 : u32,
};

@binding(0) @group(0) var<storage, read> todo_0 : array<Job_std430_0>;

@binding(1) @group(0) var<storage, read_write> later_elements_0 : array<Job_std430_0>;

@binding(3) @group(0) var<storage, read_write> kinds_0 : array<u32>;

@binding(2) @group(0) var<storage, read_write> later_counter_0 : array<atomic<u32>>;

@compute
@workgroup_size(8, 1, 1)
fn main(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S2 : u32 = id_0.x;
    var job_0 : vec3<f32> = todo_0[_S2].at_0;
    var job_1 : u32 = todo_0[_S2].kind_0;
    kinds_0[id_0.x] = job_1;
    if(job_1 > u32(1))
    {
        var job_2 : u32 = job_1 - u32(1);
        var _S3 : u32 = atomicAdd(&later_counter_0[u32(0)], u32(1));
        later_elements_0[_S3].at_0 = job_0;
        later_elements_0[_S3].kind_0 = job_2;
    }
}
