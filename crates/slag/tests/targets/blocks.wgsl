struct Clock_std140_0
{
    @align(16) time_0 : f32,
    speed_0 : f32,
};

struct SLANG_ParameterGroup_Frame_std140_0
{
    view_0 : array<vec4<f32>, i32(4)>,
    @align(16) clock_0 : Clock_std140_0,
};

@binding(0) @group(0) var<uniform> Frame_0 : SLANG_ParameterGroup_Frame_std140_0;

struct SLANG_ParameterGroup_Light_std140_0
{
    direction_0 : vec3<f32>,
    power_0 : f32,
};

@binding(3) @group(0) var<uniform> light_0 : SLANG_ParameterGroup_Light_std140_0;

struct SLANG_ParameterGroup_Table_std140_0
{
    rows_0 : array<vec4<f32>, i32(4)>,
    count_0 : i32,
};

@binding(1) @group(0) var<uniform> Table_0 : SLANG_ParameterGroup_Table_std140_0;

struct Entry_std140_0
{
    color_0 : vec3<f32>,
    weight_0 : f32,
};

@binding(2) @group(0) var<uniform> entry_0 : Entry_std140_0;

@binding(4) @group(0) var<storage, read_write> result_0 : array<vec4<f32>>;

struct SLANG_ParameterGroup_Shadow_std140_0
{
    @align(16) bias_0 : f32,
};

@binding(5) @group(0) var<uniform> Shadow_0 : SLANG_ParameterGroup_Shadow_std140_0;

@binding(6) @group(0) var Shadow_depths_0 : texture_2d<f32>;

struct Clock_0
{
    time_1 : f32,
    speed_1 : f32,
};

struct SLANG_ParameterGroup_Frame_0
{
    view_1 : mat4x4<f32>,
    clock_1 : Clock_0,
};

struct SLANG_ParameterGroup_Light_0
{
    direction_1 : vec3<f32>,
    power_1 : f32,
};

fn now_0(this_0 : SLANG_ParameterGroup_Frame_0) -> f32
{
    return this_0.clock_1.time_1 * this_0.clock_1.speed_1;
}

fn towards_0(this_1 : SLANG_ParameterGroup_Light_0, amount_0 : f32) -> vec3<f32>
{
    return this_1.direction_1 * vec3<f32>(this_1.power_1 * amount_0);
}

@compute
@workgroup_size(4, 1, 1)
fn main(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var v_0 : vec4<f32> = Table_0.rows_0[id_0.x % u32(4)] * mat4x4<f32>(Frame_0.view_0[u32(0)], Frame_0.view_0[u32(1)], Frame_0.view_0[u32(2)], Frame_0.view_0[u32(3)]) * vec4<f32>(now_0(SLANG_ParameterGroup_Frame_0(mat4x4<f32>(Frame_0.view_0[u32(0)], Frame_0.view_0[u32(1)], Frame_0.view_0[u32(2)], Frame_0.view_0[u32(3)]), Clock_0(Frame_0.clock_0.time_0, Frame_0.clock_0.speed_0))));
    result_0[id_0.x] = vec4<f32>(v_0.xyz + (towards_0(SLANG_ParameterGroup_Light_0(light_0.direction_0, light_0.power_0), 2.0f) + entry_0.color_0 * vec3<f32>(entry_0.weight_0)), Shadow_0.bias_0 + textureLoad(Shadow_depths_0, id_0.xy, i32(0)).x + f32(Table_0.count_0));
}
