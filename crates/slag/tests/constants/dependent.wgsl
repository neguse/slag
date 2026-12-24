@id(0) override count_0 : i32 = i32(4);

@id(1) override has_many_0 : bool = (count_0 > i32(16)) || (count_0 == i32(7));

@id(2) override size_0 : u32 = select(u32(count_0) * u32(4), u32(64), has_many_0);

@binding(0) @group(0) var<storage, read_write> result_0 : array<u32>;

@compute
@workgroup_size(1, 1, 1)
fn compute_main()
{
    result_0[i32(0)] = size_0;
}
