requires unrestricted_pointer_parameters;

struct Light
{
    color : vec3<f32>,
    power : f32,
    turn : mat2x3<f32>,
    on : bool,
};

struct Light_std430
{
    color : vec3<f32>,
    power : f32,
    turn : array<vec3<f32>, i32(2)>,
    on : u32,
};

struct Light_std140
{
    color : vec3<f32>,
    power : f32,
    turn : array<vec3<f32>, i32(2)>,
    on : u32,
};

fn brighter(light_0 : Light, by_0 : f32) -> Light
{
    return Light(light_0.color, light_0.power * by_0, light_0.turn, light_0.on);
}

fn lit(scene_lights_0 : ptr<storage, array<Light_std430>, read>, scene_sun_0 : ptr<uniform, Light_std140>, scene_count_0 : u32, at_0 : vec3<f32>) -> vec3<f32>
{
    var sum_0 : vec3<f32>;
    if(bool((*scene_sun_0).on))
    {
        sum_0 = (*scene_sun_0).color;
    }
    else
    {
        sum_0 = vec3<f32>(0.0f);
    }
    var sum_1 : vec3<f32> = sum_0;
    var i_0 : u32 = u32(0);
    for(;;)
    {
        if(!(i_0 < scene_count_0))
        {
            break;
        }
        sum_1 = sum_1 + (*scene_lights_0)[i_0].color * vec3<f32>((at_0 * mat2x3<f32>((*scene_lights_0)[i_0].turn[u32(0)], (*scene_lights_0)[i_0].turn[u32(1)])).x);
        i_0 = i_0 + u32(1);
    }
    return sum_1;
}

fn keep(lights_0 : ptr<storage, array<Light_std430>, read_write>, i_1 : u32, light_1 : Light)
{
    (*lights_0)[i_1].color = light_1.color;
    (*lights_0)[i_1].power = light_1.power;
    (*lights_0)[i_1].turn[u32(0)] = light_1.turn[u32(0)];
    (*lights_0)[i_1].turn[u32(1)] = light_1.turn[u32(1)];
    (*lights_0)[i_1].on = u32(light_1.on);
}

fn word(bytes_0 : ptr<storage, array<u32>, read>, at_1 : u32) -> u32
{
    return (*bytes_0)[u32(i32(at_1)) / u32(4)];
}
