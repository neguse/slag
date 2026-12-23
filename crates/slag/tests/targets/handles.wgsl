@binding(1) @group(0) var<storage, read_write> colors_0 : array<vec4<f32>>;

@binding(0) @group(1) var _slang_resource_heap_0 : binding_array<sampler>;

@binding(0) @group(1) var _slang_resource_heap_1 : binding_array<texture_2d<f32>>;

struct Material_0
{
    @align(16) base_0 : vec2<u32>,
    sampler_0 : vec2<u32>,
    scale_0 : f32,
};

struct GlobalParams_0
{
    @align(16) material_0 : Material_0,
    details_0 : array<vec4<u32>, i32(2)>,
};

@binding(0) @group(0) var<uniform> globalParams_0 : GlobalParams_0;

fn read_0(t_0 : u32, at_0 : vec2<f32>) -> vec4<f32>
{
    return textureSampleLevel(_slang_resource_heap_1[t_0], _slang_resource_heap_0[globalParams_0.material_0.sampler_0.x], at_0, 0.0f);
}

fn Load_0(this_0 : u32, location_0 : vec3<i32>) -> vec4<f32>
{
    return textureLoad(_slang_resource_heap_1[this_0], location_0.xy, location_0.z);
}

@compute
@workgroup_size(4, 1, 1)
fn shade(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var at_1 : vec2<f32> = vec2<f32>(id_0.xy) * vec2<f32>(globalParams_0.material_0.scale_0);
    colors_0[id_0.x] = read_0(globalParams_0.material_0.base_0.x, at_1) + read_0(globalParams_0.details_0[id_0.x % u32(2)].xy.x, at_1) + Load_0(globalParams_0.material_0.base_0.x, vec3<i32>(vec2<i32>(id_0.xy), i32(0)));
}
