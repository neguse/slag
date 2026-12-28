enable subgroups;
diagnostic(off, subgroup_uniformity);

@binding(0) @group(0) var<storage, read> numbers_0 : array<vec3<i32>>;

@binding(1) @group(0) var<storage, read_write> results_0 : array<vec4<i32>>;

@compute
@workgroup_size(8, 8, 1)
fn exchange(@builtin(local_invocation_index) thread_0 : u32)
{
    var own_0 : vec3<i32> = numbers_0[thread_0];
    var first_0 : vec2<bool> = vec2<bool>(subgroupBroadcastFirst(vec2<u32>((own_0.xy > vec2<i32>(i32(9))))));
    var beside_0 : bool = bool(quadSwapX(u32(first_0.y)));
    results_0[thread_0] = vec4<i32>(subgroupAnd(own_0), select(i32(0), i32(1), (bool(subgroupOr(u32(first_0.x))) && beside_0)));
}
