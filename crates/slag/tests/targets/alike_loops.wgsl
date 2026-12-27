@binding(0) @group(0) var<storage, read> given_0 : array<u32>;

@binding(1) @group(0) var<storage, read_write> found_0 : array<u32>;

struct pixelInput_0
{
    @location(0) color_0 : vec4<f32>,
};

struct pixelOutput_0
{
    @location(0) output_0 : vec4<f32>,
};

fn last_0(count_0 : u32, wanted_0 : u32, never_0 : bool) -> u32
{
    var before_0 : u32 = u32(0);
    var x_0 : u32 = given_0[i32(0)];
    var i_0 : u32 = u32(0);
    for(;;)
    {
        if(never_0 || !(i_0 < count_0))
        {
            break;
        }
        if(given_0[i_0] == wanted_0)
        {
            break;
        }
        before_0 = x_0 + u32(7);
        x_0 = x_0 * u32(3) + u32(1);
        i_0 = i_0 + u32(1);
    }
    return before_0;
}

fn own_0(count_1 : u32, thread_0 : u32) -> u32
{
    var sum_0 : u32 = u32(0);
    var i_1 : u32 = u32(0);
    for(;;)
    {
        if(!(i_1 < count_1))
        {
            break;
        }
        sum_0 = sum_0 * u32(3) + given_0[i_1 + thread_0];
        i_1 = i_1 + u32(1);
    }
    return sum_0;
}

fn few_0() -> u32
{
    var x_1 : u32 = u32(1);
    var i_2 : u32 = u32(0);
    for(;;)
    {
        if(!(i_2 < u32(4)))
        {
            break;
        }
        x_1 = x_1 * given_0[i_2] + u32(1);
        i_2 = i_2 + u32(1);
    }
    return x_1;
}

@compute
@workgroup_size(8, 1, 1)
fn main(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S2 : u32 = id_0.x;
    found_0[id_0.x] = last_0(given_0[i32(1)], given_0[i32(2)], (((_S2 * (_S2 + u32(1))) & u32(1)) != u32(0))) + own_0(given_0[i32(3)], id_0.x) + few_0();
}

@fragment
fn shade(_S3 : pixelInput_0, @builtin(position) SV_Position_0 : vec4<f32>) -> pixelOutput_0
{
    var _S4 : u32 = u32(SV_Position_0.x);
    return pixelOutput_0(_S3.color_0 * vec4<f32>(f32(last_0(given_0[i32(4)], given_0[i32(5)], (((_S4 * (_S4 + u32(1))) & u32(1)) != u32(0))))));
}
