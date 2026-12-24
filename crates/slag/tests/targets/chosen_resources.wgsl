@binding(1) @group(0) var grass_0 : texture_2d<f32>;

@binding(2) @group(0) var stone_0 : texture_2d<f32>;

@binding(3) @group(0) var layers_0 : binding_array<texture_2d<f32>, i32(4)>;

@binding(4) @group(0) var near_0 : sampler;

@binding(5) @group(0) var far_0 : sampler;

@binding(6) @group(0) var sky_texture_0 : texture_2d<f32>;

@binding(7) @group(0) var sky_sampler_0 : sampler;

@binding(8) @group(0) var ground_texture_0 : texture_2d<f32>;

@binding(9) @group(0) var ground_sampler_0 : sampler;

struct Item_0
{
    weights_0 : array<vec4<f32>, i32(2)>,
    count_0 : i32,
};

@binding(10) @group(0) var<uniform> day_0 : Item_0;

@binding(11) @group(0) var<uniform> night_0 : Item_0;

struct Item_1
{
    weights_1 : array<vec4<f32>, i32(2)>,
    count_1 : i32,
};

@binding(12) @group(0) var<storage, read_write> first_0 : array<Item_1>;

@binding(13) @group(0) var<storage, read_write> second_0 : array<Item_1>;

@binding(14) @group(0) var<storage, read_write> colors_0 : array<vec4<f32>>;

struct GlobalParams_0
{
    kind_0 : i32,
    layer_0 : u32,
};

@binding(0) @group(0) var<uniform> globalParams_0 : GlobalParams_0;

fn Load_0(location_0 : vec3<i32>) -> vec4<f32>
{
    return textureLoad(stone_0, location_0.xy, location_0.z);
}

fn Load_1(location_1 : vec3<i32>) -> vec4<f32>
{
    return textureLoad(grass_0, location_1.xy, location_1.z);
}

fn Load_2(this_0 : u32, location_2 : vec3<i32>) -> vec4<f32>
{
    return textureLoad(layers_0[this_0], location_2.xy, location_2.z);
}

@compute
@workgroup_size(4, 4, 1)
fn main(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S2 : bool = globalParams_0.kind_0 > i32(2);
    var m_0 : f32 = select(1.0f, 0.5f, _S2);
    var _S3 : vec2<f32> = vec2<f32>(id_0.xy) * vec2<f32>(0.25f);
    var _S4 : vec4<f32>;
    if(_S2)
    {
        _S4 = textureSampleLevel(grass_0, near_0, _S3, 0.0f);
    }
    else
    {
        _S4 = textureSampleLevel(stone_0, far_0, _S3, 0.0f);
    }
    var sum_0 : vec4<f32> = _S4 * vec4<f32>(m_0);
    var _S5 : bool;
    var _S6 : u32;
    switch(id_0.x)
    {
    case u32(0) :
        {
            _S5 = true;
            break;
        }
    case u32(1) :
        {
            _S5 = false;
            _S6 = globalParams_0.layer_0;
            break;
        }
    default :
        {
            _S5 = false;
            _S6 = u32(2);
            break;
        }
    }
    var _S7 : vec3<i32> = vec3<i32>(vec2<i32>(id_0.xy), i32(0));
    var _S8 : vec4<f32>;
    if(_S5)
    {
        _S8 = Load_1(_S7);
    }
    else
    {
        _S8 = Load_2(_S6, _S7);
    }
    var _S9 : bool = true;
    var sum_1 : vec4<f32> = sum_0 + _S8;
    var i_0 : i32 = i32(0);
    for(;;)
    {
        if(!(i_0 < globalParams_0.kind_0))
        {
            break;
        }
        var _S10 : vec3<i32> = vec3<i32>(i_0, i32(0), i32(0));
        var _S11 : vec4<f32>;
        if(_S9)
        {
            _S11 = Load_1(_S10);
        }
        else
        {
            _S11 = Load_0(_S10);
        }
        _S9 = !_S9;
        sum_1 = sum_1 + _S11;
        i_0 = i_0 + i32(1);
    }
    var _S12 : u32 = globalParams_0.layer_0 & u32(1);
    var _S13 : vec4<f32>;
    if(globalParams_0.kind_0 == i32(1))
    {
        _S13 = day_0.weights_0[_S12];
    }
    else
    {
        _S13 = night_0.weights_0[_S12];
    }
    var sum_2 : vec4<f32> = sum_1 + _S13;
    var _S14 : vec4<f32>;
    if(globalParams_0.layer_0 > u32(7))
    {
        _S14 = textureSampleLevel(sky_texture_0, sky_sampler_0, vec2<f32>(0.5f), 0.0f);
    }
    else
    {
        _S14 = textureSampleLevel(ground_texture_0, ground_sampler_0, vec2<f32>(0.5f), 0.0f);
    }
    var sum_3 : vec4<f32> = sum_2 + _S14;
    var _S15 : bool = globalParams_0.kind_0 > i32(3);
    var _S16 : u32 = id_0.x;
    var _S17 : u32 = id_0.y & u32(1);
    var _S18 : vec4<f32>;
    if(_S15)
    {
        _S18 = first_0[_S16].weights_1[_S17];
    }
    else
    {
        _S18 = second_0[_S16].weights_1[_S17];
    }
    var _S19 : vec4<f32> = _S18 + sum_3;
    if(_S15)
    {
        first_0[_S16].weights_1[_S17] = _S19;
    }
    else
    {
        second_0[_S16].weights_1[_S17] = _S19;
    }
    var _S20 : u32 = id_0.x;
    var _S21 : i32 = globalParams_0.kind_0;
    if(_S15)
    {
        first_0[_S20].count_1 = _S21;
    }
    else
    {
        second_0[_S20].count_1 = _S21;
    }
    colors_0[id_0.x] = sum_3;
}
