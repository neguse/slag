enable f16;

const scales_0 : array<f32, i32(3)> = array<f32, i32(3)>(1.0f, 2.0f, 4.0f);

@binding(0) @group(0) var<storage, read_write> o_0 : array<f32>;

const kernel_0 : array<vec2<f32>, i32(3)> = array<vec2<f32>, i32(3)>(vec2<f32>(0.0f, 1.0f), vec2<f32>(1.0f, 0.0f), vec2<f32>(1.0f));

const steps_0 : array<array<f32, i32(4)>, i32(2)> = array<array<f32, i32(4)>, i32(2)>(array<f32, i32(4)>(1.0f, 2.0f, 3.0f, 4.0f), array<f32, i32(4)>(5.0f, 6.0f, 7.0f, 8.0f));

const steep_0 : array<array<f32, i32(2)>, i32(2)> = array<array<f32, i32(2)>, i32(2)>(array<f32, i32(2)>(1.0f, 2.0f), array<f32, i32(2)>(3.0f, 4.0f));

const falloff_0 : array<array<f32, i32(3)>, i32(2)> = array<array<f32, i32(3)>, i32(2)>(array<f32, i32(3)>(1.0f, 2.0f, 4.0f), array<f32, i32(3)>(1.0f, 3.0f, 4.0f));

const bones_weights_0 : array<f16, i32(6)> = array<f16, i32(6)>(0.5h, 0.25h, 0.25h, 1.0h, 0.0h, 0.0h);

const bones_isFixed_0 : array<bool, i32(2)> = array<bool, i32(2)>(true, false);

const bones_at_0 : array<vec3<f32>, i32(2)> = array<vec3<f32>, i32(2)>(vec3<f32>(1.0f, 2.0f, 3.0f), vec3<f32>(4.0f, 5.0f, 6.0f));

struct Bone_0
{
    weights_0 : array<f16, i32(3)>,
    isFixed_0 : u32,
    at_0 : vec4<f32>,
};

fn sum_0(b_0 : Bone_0) -> f32
{
    var _S1 : f32;
    if(bool(b_0.isFixed_0))
    {
        _S1 = b_0.at_0.x;
    }
    else
    {
        _S1 = f32(b_0.weights_0[i32(0)] + b_0.weights_0[i32(1)] + b_0.weights_0[i32(2)]);
    }
    return _S1;
}

@compute
@workgroup_size(4, 1, 1)
fn search(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var i_0 : u32 = id_0.x;
    var k_0 : u32 = id_0.y;
    var steps_1 : u32 = select(u32(1), u32(0), (i_0 == u32(0)));
    var n_0 : u32 = u32(0);
    var steep_1 : u32 = u32(0);
    for(;;)
    {
        if(!(n_0 < k_0))
        {
            break;
        }
        n_0 = n_0 + u32(1);
        steep_1 = u32(1);
    }
    var falloff_1 : u32 = select(u32(0), u32(1), (k_0 == u32(1)));
    var row_0 : u32 = i_0 % u32(2);
    var _S3 : u32 = u32(8) * i_0;
    var _S4 : u32 = k_0 % u32(3);
    var _S5 : u32 = row_0 * u32(3) + _S4;
    o_0[_S3] = f32(bones_weights_0[_S5]);
    var _S6 : u32 = _S3 + u32(1);
    var _S7 : f32;
    if(bones_isFixed_0[row_0])
    {
        _S7 = bones_at_0[k_0 % u32(2)][i_0 % u32(3)];
    }
    else
    {
        _S7 = scales_0[_S4];
    }
    o_0[_S6] = _S7;
    o_0[_S3 + u32(2)] = kernel_0[(i_0 + k_0) % u32(3)].y;
    o_0[_S3 + u32(3)] = steps_0[steps_1][k_0 % u32(4)];
    var _S8 : u32 = k_0 % u32(2);
    o_0[_S3 + u32(4)] = steep_0[steep_1][_S8];
    var _S9 : u32 = _S8 * u32(3);
    o_0[_S3 + u32(5)] = sum_0(Bone_0(array<f16, i32(3)>(bones_weights_0[_S9], bones_weights_0[_S9 + u32(1)], bones_weights_0[_S9 + u32(2)]), u32(bones_isFixed_0[_S8]), vec4<f32>(bones_at_0[_S8], 0.0f)));
    o_0[_S3 + u32(6)] = 1.0f;
    o_0[_S3 + u32(7)] = falloff_0[falloff_1][_S4] * f32(bones_weights_0[_S5]);
}
