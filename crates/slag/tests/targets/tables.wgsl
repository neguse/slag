enable f16;

const scales_0 : array<f32, i32(3)> = array<f32, i32(3)>(1.0f, 2.0f, 4.0f);

@binding(0) @group(0) var<storage, read_write> o_0 : array<f32>;

const kernel_0 : array<vec2<f32>, i32(3)> = array<vec2<f32>, i32(3)>(vec2<f32>(0.0f, 1.0f), vec2<f32>(1.0f, 0.0f), vec2<f32>(1.0f));

const bones_weights_0 : array<f16, i32(6)> = array<f16, i32(6)>(0.5h, 0.25h, 0.25h, 1.0h, 0.0h, 0.0h);

const bones_isFixed_0 : array<bool, i32(2)> = array<bool, i32(2)>(true, false);

const bones_at_0 : array<vec3<f32>, i32(2)> = array<vec3<f32>, i32(2)>(vec3<f32>(1.0f, 2.0f, 3.0f), vec3<f32>(4.0f, 5.0f, 6.0f));

struct Bone_0
{
    weights_0 : array<f16, i32(3)>,
    isFixed_0 : bool,
    at_0 : vec3<f32>,
};

const _S3 : array<f32, i32(4)> = array<f32, i32(4)>(1.0f, 2.0f, 3.0f, 4.0f);

const _S4 : array<f32, i32(4)> = array<f32, i32(4)>(5.0f, 6.0f, 7.0f, 8.0f);

const _S5 : array<f32, i32(2)> = array<f32, i32(2)>(1.0f, 2.0f);

const _S6 : array<f32, i32(2)> = array<f32, i32(2)>(3.0f, 4.0f);

fn sum_0(b_0 : Bone_0) -> f32
{
    var _S1 : f32;
    if(b_0.isFixed_0)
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
    var steps_0 : array<f32, i32(4)>;
    if(i_0 == u32(0))
    {
        steps_0 = _S3;
    }
    else
    {
        steps_0 = _S4;
    }
    var steep_0 : array<f32, i32(2)> = _S5;
    var n_0 : u32 = u32(0);
    for(;;)
    {
        if(!(n_0 < k_0))
        {
            break;
        }
        steep_0 = _S6;
        n_0 = n_0 + u32(1);
    }
    var _S7 : u32 = u32(8) * i_0;
    var _S8 : u32 = i_0 % u32(2);
    var _S9 : u32 = k_0 % u32(3);
    o_0[_S7] = f32(bones_weights_0[_S8 * u32(3) + _S9]);
    var _S10 : u32 = _S7 + u32(1);
    var _S11 : f32;
    if(bones_isFixed_0[_S8])
    {
        _S11 = bones_at_0[k_0 % u32(2)][i_0 % u32(3)];
    }
    else
    {
        _S11 = scales_0[_S9];
    }
    o_0[_S10] = _S11;
    o_0[_S7 + u32(2)] = kernel_0[(i_0 + k_0) % u32(3)].y;
    o_0[_S7 + u32(3)] = steps_0[k_0 % u32(4)];
    var _S12 : u32 = k_0 % u32(2);
    o_0[_S7 + u32(4)] = steep_0[_S12];
    var _S13 : u32 = _S12 * u32(3);
    o_0[_S7 + u32(5)] = sum_0(Bone_0(array<f16, i32(3)>(bones_weights_0[_S13], bones_weights_0[_S13 + u32(1)], bones_weights_0[_S13 + u32(2)]), bones_isFixed_0[_S12], bones_at_0[_S12]));
    o_0[_S7 + u32(6)] = 1.0f;
}
