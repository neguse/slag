@id(0) override COUNT_0 : i32 = i32(4);

var<workgroup> values_0 : array<f32, COUNT_0>;

override _S1 : i32 = i32(2) * COUNT_0 + COUNT_0 % i32(3);

var<workgroup> sums_0 : array<i32, _S1>;

@id(1) override HAS_MANY_0 : bool = true;

override _S2 : i32 = select(i32(2), COUNT_0, HAS_MANY_0);

var<workgroup> pairs_0 : array<array<vec2<u32>, i32(3)>, _S2>;

@binding(0) @group(0) var<storage, read_write> written_0 : array<f32>;

fn read_0(i_0 : i32) -> f32
{
    return values_0[i_0];
}

@compute
@workgroup_size(4, 1, 1)
fn main(@builtin(local_invocation_index) nr_0 : u32)
{
    values_0[nr_0] = f32(nr_0);
    values_0[nr_0] = values_0[nr_0] + 1.0f;
    sums_0[nr_0] = i32(2);
    pairs_0[nr_0][i32(1)].y = nr_0;
    workgroupBarrier();
    written_0[nr_0] = read_0(i32(nr_0)) + f32(sums_0[i32(0)]) + f32(pairs_0[nr_0][i32(1)].y);
}
