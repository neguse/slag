@id(0) override columns_0 : i32 = i32(4);

@binding(0) @group(0) var<storage, read_write> result_0 : array<u32>;

@id(1) override rows_0 : u32 = u32(8);

@compute
@workgroup_size(u32(columns_0), rows_0, 2)
fn compute_main(@builtin(global_invocation_id) id_0 : vec3<u32>, @builtin(local_invocation_index) index_0 : u32)
{
    result_0[id_0.x] = index_0 * u32(columns_0);
}
