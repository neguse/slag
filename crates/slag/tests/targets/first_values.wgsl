struct Light_0
{
    color_0 : vec3<f32>,
    turn_0 : mat2x2<f32>,
};

var<private> light_0 : Light_0 = Light_0(vec3<f32>(6.0f, 4.0f, 4.0f), mat2x2<f32>(vec2<f32>(2.0f, 0.0f), vec2<f32>(2.0f)));

const corner_0 : mat3x3<f32> = mat3x3<f32>(vec3<f32>(1.0f, 2.0f, 3.0f), vec3<f32>(5.0f, 6.0f, 7.0f), vec3<f32>(9.0f, 10.0f, 11.0f));

const row_0 : vec3<f32> = vec3<f32>(5.0f, 6.0f, 7.0f);

var<private> table_0 : array<f32, i32(6)> = array<f32, i32(6)>(0.0f, 1.0f, 4.0f, 9.0f, -1.0f, 25.0f);

var<private> length_0 : i32 = i32(5);

@binding(0) @group(0) var<storage, read_write> o_0 : array<f32>;

@compute
@workgroup_size(1, 1, 1)
fn fill(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var i_0 : u32 = id_0.x;
    var _S2 : u32 = i_0 % u32(3);
    light_0.color_0[_S2] = light_0.color_0[_S2] + corner_0[_S2].z;
    var _S3 : u32 = u32(4) * i_0;
    o_0[_S3] = light_0.color_0.y + light_0.turn_0[i_0 & u32(1)].x;
    o_0[_S3 + u32(1)] = row_0[_S2];
    o_0[_S3 + u32(2)] = table_0[i_0 % u32(6)];
    o_0[_S3 + u32(3)] = f32(length_0);
}
