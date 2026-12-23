@binding(0) @group(0) var<storage, read_write> out_0 : array<i32>;

const table_0 : array<array<i32, i32(3)>, i32(2)> = array<array<i32, i32(3)>, i32(2)>(array<i32, i32(3)>(i32(1), i32(2), i32(3)), array<i32, i32(3)>(i32(4), i32(5), i32(6)));

@compute
@workgroup_size(4, 1, 1)
fn main_cs(@builtin(local_invocation_index) groupIndex_0 : u32)
{
    out_0[groupIndex_0 % u32(4)] = table_0[groupIndex_0 % u32(2)][groupIndex_0 % u32(3)];
}
