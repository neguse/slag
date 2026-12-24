var<workgroup> alive_0 : atomic<u32>;

struct Spring_std140_0
{
    center_0 : vec3<f32>,
    stiffness_0 : f32,
};

struct Settings_std140_0
{
    spring_0 : Spring_std140_0,
    step_0 : f32,
    count_0 : u32,
};

@binding(0) @group(0) var<uniform> settings_0 : Settings_std140_0;

struct Particle_std430_0
{
    position_0 : vec3<f32>,
    age_0 : f32,
    velocity_0 : vec3<f32>,
    flags_0 : u32,
};

@binding(1) @group(0) var<storage, read> before_0 : array<Particle_std430_0>;

@binding(2) @group(0) var<storage, read_write> after_0 : array<Particle_std430_0>;

@binding(3) @group(0) var<storage, read_write> total_0 : array<atomic<u32>>;

@binding(4) @group(0) var<storage, read_write> log_0 : array<u32>;

struct Spring_0
{
    center_1 : vec3<f32>,
    stiffness_1 : f32,
};

fn Gravity_at_0(position_1 : vec3<f32>) -> vec3<f32>
{
    return vec3<f32>(0.0f, -9.8000001907348633f, 0.0f);
}

fn pull_0(position_2 : vec3<f32>) -> vec3<f32>
{
    return Gravity_at_0(position_2);
}

fn Spring_at_0(this_0 : Spring_0, position_3 : vec3<f32>) -> vec3<f32>
{
    return (this_0.center_1 - position_3) * vec3<f32>(this_0.stiffness_1);
}

fn pull_1(force_0 : Spring_0, position_4 : vec3<f32>) -> vec3<f32>
{
    return Spring_at_0(force_0, position_4);
}

@compute
@workgroup_size(16, 1, 1)
fn step_main(@builtin(global_invocation_id) id_0 : vec3<u32>, @builtin(local_invocation_index) index_0 : u32)
{
    var _S2 : bool = index_0 == u32(0);
    if(_S2)
    {
        atomicStore(&alive_0, u32(0));
    }
    workgroupBarrier();
    if(id_0.x < settings_0.count_0)
    {
        var _S3 : u32 = id_0.x;
        var p_0 : vec3<f32> = before_0[_S3].position_0;
        var p_1 : u32 = before_0[_S3].flags_0;
        var p_2 : vec3<f32> = before_0[_S3].velocity_0 + (pull_0(p_0) + pull_1(Spring_0(settings_0.spring_0.center_0, settings_0.spring_0.stiffness_0), p_0)) * vec3<f32>(settings_0.step_0);
        var p_3 : vec3<f32> = p_0 + p_2 * vec3<f32>(settings_0.step_0);
        var p_4 : f32 = before_0[_S3].age_0 + settings_0.step_0;
        var p_5 : f32;
        var p_6 : vec3<f32>;
        var p_7 : u32;
        switch(p_1 & u32(3))
        {
        case u32(0) :
            {
                p_5 = p_4;
                p_6 = p_2 * vec3<f32>(0.5f);
                p_7 = p_1;
            }
        case u32(1), u32(2) :
            {
                p_5 = p_4;
                p_6 = p_2;
                p_7 = p_1 | u32(4);
            }
        default :
            {
                p_5 = 0.0f;
                p_6 = p_2;
                p_7 = p_1;
            }
        }
        var _S4 : u32 = id_0.x;
        after_0[_S4].position_0 = p_3;
        after_0[_S4].age_0 = p_5;
        after_0[_S4].velocity_0 = p_6;
        after_0[_S4].flags_0 = p_7;
        atomicAdd(&alive_0, u32(1));
    }
    workgroupBarrier();
    if(_S2)
    {
        var count_1 : u32 = atomicLoad(&alive_0);
        var earlier_0 : u32 = atomicAdd(&total_0[i32(0)], count_1);
        var _S5 : vec3<u32> = vec3<u32>(earlier_0, count_1, bitcast<u32>(settings_0.step_0));
        log_0[u32(4)] = _S5.x;
        log_0[u32(5)] = _S5.y;
        log_0[u32(6)] = _S5.z;
    }
}
