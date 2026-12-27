struct Lamp_std140_0
{
    color_0 : vec3<f32>,
    power_0 : f32,
    reach_0 : array<vec4<f32>, i32(2)>,
};

@binding(0) @group(0) var<uniform> lamps_0 : array<Lamp_std140_0, i32(3)>;

struct Tint_std140_0
{
    @align(16) amount_0 : f32,
};

@binding(1) @group(0) var<uniform> tints_0 : array<Tint_std140_0, i32(2)>;

@binding(2) @group(0) var<uniform> plain_0 : array<vec4<f32>, i32(2)>;

@binding(3) @group(0) var<storage, read_write> result_0 : array<vec4<f32>>;

struct Lamp_0
{
    color_1 : vec4<f32>,
    power_1 : f32,
    reach_1 : array<f32, i32(2)>,
};

fn shine_0(lamp_0 : Lamp_0, distance_0 : f32) -> vec3<f32>
{
    var t_0 : f32;
    if(distance_0 < lamp_0.reach_1[i32(0)])
    {
        t_0 = 1.0f;
    }
    else
    {
        t_0 = lamp_0.reach_1[i32(1)];
    }
    return lamp_0.color_1.xyz * vec3<f32>(lamp_0.power_1 * t_0);
}

@compute
@workgroup_size(4, 1, 1)
fn main(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S2 : u32 = id_0.y;
    var _S3 : u32 = id_0.z;
    var _S4 : vec3<f32> = shine_0(Lamp_0(vec4<f32>(lamps_0[_S2].color_0, 0.0f), lamps_0[_S2].power_0, array<f32, i32(2)>(lamps_0[_S2].reach_0[u32(0)].x, lamps_0[_S2].reach_0[u32(1)].x)), 1.0f) + shine_0(Lamp_0(vec4<f32>(lamps_0[_S3].color_0, 0.0f), lamps_0[_S3].power_0, array<f32, i32(2)>(lamps_0[_S3].reach_0[u32(0)].x, lamps_0[_S3].reach_0[u32(1)].x)), 2.0f);
    result_0[id_0.x] = vec4<f32>(_S4, lamps_0[u32(0)].power_0);
    var _S5 : u32 = id_0.x;
    result_0[_S5] = result_0[_S5] * (plain_0[id_0.y] * vec4<f32>(tints_0[id_0.y].amount_0));
}
