struct Range_0
{
    low_0 : f32,
    high_0 : f32,
};

var<private> range_0 : Range_0 = Range_0(0.0f, 1.0f);

struct Counter_0
{
    next_0 : i32,
    step_0 : i32,
};

var<private> counter_0 : Counter_0 = Counter_0(i32(7), i32(2));

@binding(0) @group(0) var<storage, read_write> result_0 : array<f32>;

fn next_1() -> i32
{
    counter_0.next_0 = counter_0.next_0 + counter_0.step_0;
    return counter_0.next_0;
}

@compute
@workgroup_size(1, 1, 1)
fn run(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    if(id_0.x > u32(3))
    {
        var _S2 : i32 = next_1();
        range_0.low_0 = f32(_S2);
    }
    var _S3 : u32 = id_0.x;
    var _S4 : f32 = range_0.low_0 + range_0.high_0;
    var _S5 : i32 = next_1();
    result_0[_S3] = _S4 + f32(_S5);
}
