@binding(1) @group(0) var<storage, read_write> colors_0 : array<vec4<f32>>;

@binding(4) @group(1) var _slang_resource_heap_0 : binding_array<texture_2d<f32>>;

@binding(3) @group(1) var _slang_resource_heap_1 : binding_array<sampler>;

struct GlobalParams_std140_0
{
    base_0 : vec2<u32>,
    sampler_0 : vec2<u32>,
};

@binding(0) @group(0) var<uniform> globalParams_0 : GlobalParams_std140_0;

@compute
@workgroup_size(4, 1, 1)
fn shade(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    colors_0[id_0.x] = textureSampleLevel(_slang_resource_heap_0[globalParams_0.base_0.x], _slang_resource_heap_1[globalParams_0.sampler_0.x], vec2<f32>(id_0.xy), 0.0f);
}
