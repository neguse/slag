enable subgroups;
enable subgroup_size_control;

@compute
@workgroup_size(32, 1, 1)
@subgroup_size(32)
fn run()
{
}
