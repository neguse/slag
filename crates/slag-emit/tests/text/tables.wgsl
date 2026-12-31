@binding(0) @group(0) var<storage, read_write> out_0 : array<i32>;

@binding(1) @group(0) var<storage, read> ids_0 : array<u32>;

const table_0 : array<array<i32, i32(3)>, i32(2)> = array<array<i32, i32(3)>, i32(2)>(array<i32, i32(3)>(i32(1), i32(2), i32(3)), array<i32, i32(3)>(i32(4), i32(5), i32(6)));

@compute
@workgroup_size(4, 1, 1)
fn main_cs()
{
    var _S2 : u32 = ids_0[u32(0)];
    out_0[_S2 % u32(4)] = table_0[_S2 % u32(2)][_S2 % u32(3)];
}
