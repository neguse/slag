@binding(0) @group(0) var<storage, read_write> out_0 : array<u32>;

@id(3) override width_0 : i32 = i32(8);

@id(4) override height_0 : u32 = u32(0);

@compute
@workgroup_size(u32(width_0), height_0, 2)
fn main_cs()
{
    out_0[u32(0)] = u32(1);
}
