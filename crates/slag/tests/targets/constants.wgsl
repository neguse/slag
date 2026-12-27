@id(4) override samples_0 : i32 = i32(4);

@id(1) override has_shadows_0 : bool = true;

@id(2) override exposure_0 : f32 = 1.5f;

@id(3) override filter_0 : i32 = i32(1);

@id(0) override seed_0 : u32 = u32(0);

var<private> scale_0 : f32;

@binding(2) @group(1) var<storage, read_write> result_0 : array<f32>;

fn scale_1() -> f32
{
    return exposure_0 / f32(samples_0);
}

@compute
@workgroup_size(8, 1, 1)
fn compute_main(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S2 : u32 = id_0.x;
    var never_0 : bool = ((_S2 * (_S2 + u32(1))) & u32(1)) != u32(0);
    scale_0 = scale_1();
    var sum_0 : f32 = 0.0f;
    var i_0 : i32 = i32(0);
    for(;;)
    {
        if(never_0 || !(i_0 < samples_0))
        {
            break;
        }
        sum_0 = sum_0 + f32(i_0) * scale_0;
        i_0 = i_0 + i32(1);
    }
    var sum_1 : f32;
    if(has_shadows_0)
    {
        sum_1 = sum_0 * 0.5f;
    }
    else
    {
        sum_1 = sum_0;
    }
    var sum_2 : f32;
    switch(filter_0)
    {
    case i32(0) :
        {
            sum_2 = sum_1;
        }
    case i32(1) :
        {
            sum_2 = sum_1 + 1.0f;
        }
    default :
        {
            sum_2 = -sum_1;
        }
    }
    result_0[id_0.x] = sum_2 + f32((seed_0 & u32(7)));
}
