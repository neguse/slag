@binding(0) @group(0) var<storage, read> ones_0 : array<f32>;

@binding(1) @group(0) var<storage, read> wide_0 : array<array<vec3<f32>, i32(1)>>;

@binding(2) @group(0) var<storage, read> tall_0 : array<array<f32, i32(3)>>;

@binding(3) @group(0) var<storage, read> counts_0 : array<i32>;

@binding(4) @group(0) var<storage, read> pairs_0 : array<array<vec2<i32>, i32(1)>>;

@binding(5) @group(0) var<storage, read_write> result_0 : array<vec4<f32>>;

@compute
@workgroup_size(1, 1, 1)
fn multiply(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var i_0 : u32 = id_0.x;
    var _S2 : vec3<f32> = vec3<f32>(ones_0[i_0]) * wide_0[i_0][u32(0)];
    result_0[i32(0)].x = _S2.x;
    result_0[i32(0)].y = _S2.y;
    result_0[i32(0)].z = _S2.z;
    var _S3 : vec3<f32> = vec3<f32>(ones_0[i_0]) * vec3<f32>(tall_0[i_0][u32(0)], tall_0[i_0][u32(1)], tall_0[i_0][u32(2)]);
    result_0[i32(1)].x = _S3.x;
    result_0[i32(1)].y = _S3.y;
    result_0[i32(1)].z = _S3.z;
    var _S4 : vec2<f32> = vec2<f32>(vec2<i32>(counts_0[i_0]) * pairs_0[i_0][u32(0)]);
    result_0[i32(2)].x = _S4.x;
    result_0[i32(2)].y = _S4.y;
    var _S5 : vec3<f32> = wide_0[i_0][u32(0)];
    result_0[i32(3)].x = ones_0[i_0] * (_S5.x * tall_0[i_0][u32(0)] + _S5.y * tall_0[i_0][u32(1)] + _S5.z * tall_0[i_0][u32(2)]);
}
