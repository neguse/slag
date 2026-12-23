struct U_0
{
    @align(16) limit_0 : u32,
    scale_0 : f32,
    mode_0 : i32,
    bias_0 : vec2<f32>,
};

@binding(0) @group(0) var<uniform> u_0 : U_0;

@binding(1) @group(0) var<storage, read_write> out_0 : array<vec4<f32>>;

fn never_0(x_0 : i32) -> i32
{
    switch(x_0)
    {
    case i32(0) :
        {
            return i32(1);
        }
    default :
        {
            return i32(2);
        }
    }
}

fn swap_0(n_0 : u32) -> u32
{
    var a_0 : u32 = u32(0);
    var b_0 : u32 = u32(1);
    var i_0 : u32 = u32(0);
    var _S1 : u32;
    var _S2 : u32;
    for(;;)
    {
        if(i_0 >= n_0)
        {
            _S1 = a_0;
            _S2 = b_0;
            break;
        }
        if((i_0 & u32(1)) == u32(0))
        {
            i_0 = i_0 + u32(1);
            var _S3 : u32 = a_0;
            a_0 = b_0;
            b_0 = _S3;
            continue;
        }
        var _S4 : u32 = b_0 + u32(2);
        var _S5 : u32 = _S4 * _S4;
        if(_S5 > u32(100))
        {
        }
        i_0 = i_0 + u32(1);
        var _S6 : u32 = a_0;
        a_0 = b_0;
        b_0 = _S6;
    }
    return _S1 << _S2;
}

fn early_0(x_1 : f32) -> f32
{
    if(x_1 < 0.0f)
    {
        return -x_1;
    }
    return sqrt(x_1);
}

@compute
@workgroup_size(4, 4, 1)
fn main_cs(@builtin(global_invocation_id) dispatchThreadID_0 : vec3<u32>)
{
    var _S8 : u32 = dispatchThreadID_0.x;
    var _S9 : f32 = early_0(f32(swap_0(u_0.limit_0)));
    var _S10 : f32;
    switch(never_0(u_0.mode_0))
    {
    case i32(1), i32(3) :
        {
            _S10 = _S9;
            break;
        }
    case i32(2) :
        {
            _S10 = 2.0f;
            break;
        }
    default :
        {
            _S10 = -1.0f;
            break;
        }
    }
    var v_0 : vec4<f32> = vec4<f32>(0.0f);
    v_0[_S8] = _S10;
    v_0.z = vec2<f32>(0.5f, 0.25f).x;
    v_0.y = vec2<f32>(0.5f, 0.25f).y;
    out_0[_S8] = v_0;
}
