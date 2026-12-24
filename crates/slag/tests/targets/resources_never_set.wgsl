@binding(1) @group(0) var grass_0 : texture_2d<f32>;

@binding(2) @group(0) var near_0 : sampler;

struct Item_0
{
    color_0 : vec4<f32>,
    count_0 : u32,
};

@binding(3) @group(0) var<uniform> day_0 : Item_0;

struct Item_1
{
    color_1 : vec4<f32>,
    count_1 : u32,
};

@binding(4) @group(0) var<storage, read_write> items_0 : array<Item_1>;

@binding(5) @group(0) var<storage, read_write> colors_0 : array<vec4<f32>>;

struct GlobalParams_0
{
    kind_0 : i32,
};

@binding(0) @group(0) var<uniform> globalParams_0 : GlobalParams_0;

fn shade_0(m_0 : f32, uv_0 : vec2<f32>) -> vec4<f32>
{
    var sum_0 : vec4<f32> = textureSampleLevel(grass_0, near_0, uv_0, 0.0f) * vec4<f32>(m_0);
    var sum_1 : vec4<f32>;
    if(globalParams_0.kind_0 == i32(7))
    {
        sum_1 = sum_0 + vec4<f32>(0.0f);
    }
    else
    {
        sum_1 = sum_0;
    }
    return sum_1;
}

fn Load_0(location_0 : vec3<i32>) -> vec4<f32>
{
    return textureLoad(grass_0, location_0.xy, location_0.z);
}

fn Load_1(location_1 : vec3<i32>) -> vec4<f32>
{
    return vec4<f32>(0.0f);
}

@compute
@workgroup_size(4, 4, 1)
fn main(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var sum_2 : vec4<f32> = shade_0(0.5f, vec2<f32>(id_0.xy) * vec2<f32>(0.25f));
    var sum_3 : vec4<f32>;
    if(globalParams_0.kind_0 == i32(1))
    {
        sum_3 = sum_2 + Load_1(vec3<i32>(vec2<i32>(id_0.xy), i32(0)));
    }
    else
    {
        sum_3 = sum_2;
    }
    var sum_4 : vec4<f32>;
    if(globalParams_0.kind_0 == i32(2))
    {
        sum_4 = sum_3 + vec4<f32>(0.0f);
    }
    else
    {
        sum_4 = sum_3;
    }
    var sum_5 : vec4<f32>;
    if(globalParams_0.kind_0 == i32(3))
    {
        sum_5 = sum_4 + vec4<f32>(0.0f);
    }
    else
    {
        sum_5 = sum_4;
    }
    var sum_6 : vec4<f32> = sum_5 + day_0.color_0;
    var sum_7 : vec4<f32>;
    if(globalParams_0.kind_0 == i32(4))
    {
        sum_7 = sum_6 + vec4<f32>(0.0f);
    }
    else
    {
        sum_7 = sum_6;
    }
    var sum_8 : vec4<f32> = sum_7 + Load_0(vec3<i32>(vec2<i32>(id_0.xy), i32(1)));
    items_0[id_0.x].count_1 = u32(1);
    colors_0[id_0.x] = sum_8;
}
