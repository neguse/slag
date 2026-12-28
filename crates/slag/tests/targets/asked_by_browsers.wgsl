enable subgroups;
diagnostic(off, subgroup_uniformity);

var<workgroup> total_0 : u32;

@binding(0) @group(0) var<storage, read_write> results_0 : array<u32>;

@compute
@workgroup_size(8, 1, 1)
fn sums(@builtin(local_invocation_index) i_0 : u32)
{
    if(i_0 > u32(2))
    {
        results_0[i_0] = subgroupAdd(i_0);
    }
    var _S2 : u32 = u32(8) + i_0;
    total_0 = total_0 + u32(1);
    results_0[_S2] = total_0;
}
