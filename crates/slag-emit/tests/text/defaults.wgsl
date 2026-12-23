@id(1) override count_0 : i32 = i32(2);

@id(3) override size_0 : u32 = u32(count_0) * u32(4);

@id(2) override is_large_0 : bool = count_0 > i32(16);

@id(4) override step_0 : f32 = select(1.0f, 0.5f, is_large_0);

@binding(0) @group(0) var<storage, read_write> out_0 : array<f32>;

@compute
@workgroup_size(1, 1, 1)
fn main_cs()
{
    out_0[size_0] = step_0;
}
