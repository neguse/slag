enable subgroups;

@binding(0) @group(0) var<storage, read_write> sums_0 : array<f32>;

struct Pair_0
{
    a_0 : f32,
    b_0 : f32,
};

fn sum_of_0(p_0 : Pair_0) -> f32
{
    return p_0.a_0 + p_0.b_0;
}

@compute
@workgroup_size(4, 1, 1)
fn main(@builtin(global_invocation_id) at_0 : vec3<u32>)
{
    var _S2 : u32 = at_0.x;
    var _S3 : f32 = sum_of_0(Pair_0(f32(at_0.x), 0.5f));
    sums_0[_S2] = _S3;
}
