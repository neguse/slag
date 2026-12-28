@binding(0) @group(0) var<storage, read_write> result_0 : array<u32>;

@compute
@workgroup_size(1, 1, 1)
fn main(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S2 : u32 = id_0.x;
    result_0[_S2 / u32(4)] = vec2<u32>(u32(2309737967), u32(19088743)).x;
    result_0[_S2 / u32(4) + u32(1)] = vec2<u32>(u32(2309737967), u32(19088743)).y;
    var _S3 : u32 = id_0.y;
    result_0[_S3 / u32(4)] = vec2<u32>(u32(0)).x;
    result_0[_S3 / u32(4) + u32(1)] = vec2<u32>(u32(0)).y;
    var _S4 : u32 = id_0.z;
    result_0[_S4 / u32(4)] = vec2<u32>(u32(0), u32(3219128320)).x;
    result_0[_S4 / u32(4) + u32(1)] = vec2<u32>(u32(0), u32(3219128320)).y;
}
