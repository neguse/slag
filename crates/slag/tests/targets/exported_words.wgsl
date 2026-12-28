struct distance
{
    far_0 : f32,
};

fn saturate_0(x_0 : f32) -> f32
{
    return x_0 * 2.0f;
}

fn fract_0(x_1 : f32) -> f32
{
    return x_1 * 3.0f;
}

fn mix_0(a_0 : f32, b_0 : f32) -> f32
{
    return a_0 - b_0;
}

fn lerp(a_1 : f32, b_1 : f32) -> f32
{
    return a_1 + b_1;
}

fn all_of_them(x_2 : vec3<f32>) -> vec3<f32>
{
    return saturate(x_2) + fract(x_2) + mix(x_2, x_2.zyx, vec3<f32>(0.5f)) + vec3<f32>(mix_0(x_2.x, 2.0f));
}

fn far(d_0 : distance) -> f32
{
    return d_0.far_0;
}

fn length(x_3 : f32) -> f32
{
    return x_3 * 4.0f;
}

fn around(x_4 : f32) -> f32
{
    return length(x_4) * 2.0f;
}

fn _S1(a_2 : u32, b_2 : u32) -> u32
{
    var _S2 : u32 = ((a_2 >> u32(1)) / b_2) << u32(1);
    var _S3 : u32 = a_2 - _S2 * b_2;
    var _S4 : u32 = u32((_S3 >= b_2));
    var c_0 : u32 = _S2 + _S4;
    return c_0 * c_0 + (_S3 - b_2 * _S4);
}
